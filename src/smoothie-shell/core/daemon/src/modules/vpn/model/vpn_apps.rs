use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use toml_edit::DocumentMut;

use super::files::Paths;
use crate::util::installed_package;

const SERVICE_TABLE: &str = "service";
const APP_TABLE: &str = "app";
const INTERFACE_KEY: &str = "interface";
const CURATED_EXTENSION: &str = "toml";
const APPLICATIONS: &str = "usr/share/applications/";
const DESKTOP_EXTENSION: &str = ".desktop";
const FILES_HEADER: &str = "%FILES%";
const DESKTOP_ENTRY: &str = "[Desktop Entry]";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::modules::vpn) struct VpnApp {
    pub package: String,
    pub name: String,
    pub desktop: Option<String>,
    pub interfaces: Vec<String>,
}

#[derive(PartialEq)]
struct Stamp {
    folders: Vec<(PathBuf, Option<SystemTime>)>,
    curated: Vec<(PathBuf, Option<SystemTime>)>,
}

static LAST_READ: Mutex<Option<(Stamp, Vec<VpnApp>)>> = Mutex::new(None);

struct Listed {
    package: String,
    name: Option<String>,
    interfaces: Vec<String>,
}

pub(in crate::modules::vpn) fn installed(paths: &Paths) -> Vec<VpnApp> {
    let files = curated_files(&paths.curated);
    let stamp = Stamp {
        folders: [&paths.curated, &paths.pacman_local]
            .map(|folder| (folder.clone(), modified(folder)))
            .into(),
        curated: files.iter().map(|f| (f.clone(), modified(f))).collect(),
    };
    let mut last = LAST_READ.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, apps)) = last.as_ref().filter(|(seen, _)| *seen == stamp) {
        return apps.clone();
    }
    let apps = read_installed(paths, &files);
    *last = Some((stamp, apps.clone()));
    apps
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn read_installed(paths: &Paths, curated: &[PathBuf]) -> Vec<VpnApp> {
    let listed = listed_in(curated);
    if listed.is_empty() {
        return Vec::new();
    }
    let folders: HashMap<String, PathBuf> = installed_package::folders(&paths.pacman_local)
        .filter(|f| listed.iter().any(|l| l.package == f.name))
        .map(|f| (f.name, f.path))
        .collect();
    listed
        .into_iter()
        .filter_map(|l| {
            let folder = folders.get(&l.package)?;
            let desktop = desktop_file(folder);
            let name = l
                .name
                .or_else(|| {
                    desktop
                        .as_deref()
                        .and_then(|d| desktop_name(&paths.root.join(d)))
                })
                .unwrap_or_else(|| l.package.clone());
            Some(VpnApp {
                name,
                desktop: desktop.as_deref().map(desktop_id),
                package: l.package,
                interfaces: l.interfaces,
            })
        })
        .collect()
}

fn curated_files(curated: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(curated) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == CURATED_EXTENSION))
        .collect();
    files.sort();
    files
}

fn listed_in(files: &[PathBuf]) -> Vec<Listed> {
    let mut listed: Vec<Listed> = Vec::new();
    for file in files {
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        match text.parse::<DocumentMut>() {
            Ok(document) => listed.extend(vpn_services(&document)),
            Err(e) => log::warn!("vpn: reading {}: {e}", file.display()),
        }
    }
    listed
}

fn tables<'document>(
    document: &'document DocumentMut,
    kind: &str,
) -> impl Iterator<Item = &'document toml_edit::Table> {
    document
        .get(kind)
        .and_then(|item| item.as_array_of_tables())
        .into_iter()
        .flatten()
}

fn curated_name(document: &DocumentMut, package: &str) -> Option<String> {
    tables(document, APP_TABLE)
        .filter(|table| table.get("package").and_then(|p| p.as_str()) == Some(package))
        .find_map(|table| table.get("name")?.as_str().map(String::from))
}

fn vpn_services(document: &DocumentMut) -> Vec<Listed> {
    tables(document, SERVICE_TABLE)
        .filter_map(|table| {
            let package = table.get("package")?.as_str()?.to_string();
            let interfaces = table
                .get(INTERFACE_KEY)?
                .as_array()?
                .iter()
                .filter_map(|name| name.as_str())
                .map(String::from)
                .collect();
            Some(Listed {
                name: curated_name(document, &package),
                package,
                interfaces,
            })
        })
        .collect()
}

fn desktop_file(package_folder: &Path) -> Option<String> {
    let files = fs::read_to_string(package_folder.join("files")).ok()?;
    files
        .lines()
        .skip_while(|line| *line != FILES_HEADER)
        .find(|line| line.starts_with(APPLICATIONS) && line.ends_with(DESKTOP_EXTENSION))
        .map(String::from)
}

fn desktop_id(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

fn desktop_name(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    text.lines()
        .skip_while(|line| line.trim() != DESKTOP_ENTRY)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| line.strip_prefix("Name="))
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_table_with_an_interface_key_names_a_vpn_app() {
        let document: DocumentMut = r#"
[[app]]
package = "mullvad-vpn"
name = "Mullvad"

[[service]]
package = "mullvad-vpn"
start = ["mullvad-daemon.service"]
interface = ["wg0-mullvad"]

[[service]]
package = "surfshark-client"
interface = []

[[service]]
package = "docker"
start = ["docker.socket"]
"#
        .parse()
        .unwrap();
        let listed = vpn_services(&document);
        let packages: Vec<&str> = listed.iter().map(|l| l.package.as_str()).collect();
        assert_eq!(packages, ["mullvad-vpn", "surfshark-client"]);
        assert_eq!(listed[0].interfaces, ["wg0-mullvad"]);
        assert!(listed[1].interfaces.is_empty());
        assert_eq!(listed[0].name.as_deref(), Some("Mullvad"));
        assert_eq!(listed[1].name, None);
    }

    #[test]
    fn a_reread_sees_an_app_installed_since() {
        let root = std::env::temp_dir().join(format!("smoothie-vpn-apps-{}", std::process::id()));
        let paths = Paths::under(&root, &root.join("state"));
        fs::create_dir_all(&paths.curated).unwrap();
        fs::write(
            paths.curated.join("vpn.toml"),
            "[[service]]\npackage = \"mullvad-vpn\"\ninterface = [\"wg0-mullvad\"]\n",
        )
        .unwrap();
        fs::create_dir_all(&paths.pacman_local).unwrap();
        assert!(installed(&paths).is_empty());
        let folder = paths.pacman_local.join("mullvad-vpn-2025.14-1");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("files"), "%FILES%\n").unwrap();
        fs::File::open(&paths.pacman_local)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH)
            .unwrap();
        let names: Vec<String> = installed(&paths).into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["mullvad-vpn"]);
        fs::remove_dir_all(&root).unwrap();
    }
}
