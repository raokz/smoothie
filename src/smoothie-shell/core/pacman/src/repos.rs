use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

pub const PACMAN_CONF: &str = "/etc/pacman.conf";
const PACMAN_CONF_TOOL: &str = "pacman-conf";
const REPO_LIST_ARG: &str = "--repo-list";
const REPO_ARG: &str = "--repo";
const SERVER_KEY: &str = "Server";
const LOG_FILE_KEY: &str = "LogFile";
const IGNORED_PACKAGES_KEY: &str = "IgnorePkg";
const IGNORED_GROUPS_KEY: &str = "IgnoreGroup";
const INCLUDE_KEY: &str = "Include";
const COMMENT_START: char = '#';
const GLOB_CHARACTERS: [char; 3] = ['*', '?', '['];
const HIDDEN_START: &[u8] = b".";

pub fn configured_repos() -> io::Result<Vec<String>> {
    let listed = pacman_conf(&[REPO_LIST_ARG])?;
    let mut repos: Vec<String> = Vec::new();
    for repo in listed.lines().map(str::trim) {
        if !repo.is_empty() && !repos.iter().any(|known| known == repo) {
            repos.push(repo.to_owned());
        }
    }
    Ok(repos)
}

pub fn repo_servers(repo: &str) -> io::Result<Vec<String>> {
    configured_values(&[REPO_ARG, repo, SERVER_KEY])
}

pub fn log_file() -> io::Result<PathBuf> {
    Ok(PathBuf::from(pacman_conf(&[LOG_FILE_KEY])?.trim()))
}

#[derive(Clone, Default, Debug)]
pub struct Ignored {
    packages: Vec<String>,
    groups: Vec<String>,
}

impl Ignored {
    pub fn configured() -> io::Result<Ignored> {
        Ok(Ignored {
            packages: configured_values(&[IGNORED_PACKAGES_KEY])?,
            groups: configured_values(&[IGNORED_GROUPS_KEY])?,
        })
    }

    #[cfg(any(test, feature = "test-fixtures"))]
    #[must_use]
    pub fn of(packages: &[&str], groups: &[&str]) -> Ignored {
        let owned = |patterns: &[&str]| patterns.iter().copied().map(str::to_owned).collect();
        Ignored {
            packages: owned(packages),
            groups: owned(groups),
        }
    }

    #[must_use]
    pub fn covers<'group>(
        &self,
        package: &str,
        groups: impl IntoIterator<Item = &'group str>,
    ) -> bool {
        any_matches(&self.packages, package)
            || groups
                .into_iter()
                .any(|group| any_matches(&self.groups, group))
    }
}

fn any_matches(patterns: &[String], name: &str) -> bool {
    patterns
        .iter()
        .any(|pattern| name_matches(pattern.as_bytes(), name.as_bytes()))
}

fn configured_values(args: &[&str]) -> io::Result<Vec<String>> {
    Ok(pacman_conf(args)?
        .lines()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect())
}

fn pacman_conf(args: &[&str]) -> io::Result<String> {
    let output = Command::new(PACMAN_CONF_TOOL).args(args).output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "{PACMAN_CONF_TOOL} {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[must_use]
pub fn config_files(conf: &Path) -> Vec<PathBuf> {
    let mut files = vec![conf.to_owned()];
    let mut next = 0;
    while let Some(file) = files.get(next) {
        next += 1;
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        for included in included_paths(&text).flat_map(|pattern| matched(Path::new(pattern))) {
            if !files.contains(&included) {
                files.push(included);
            }
        }
    }
    files
}

fn included_paths(conf: &str) -> impl Iterator<Item = &str> {
    conf.lines().filter_map(|line| {
        let line = line.split(COMMENT_START).next().unwrap_or_default();
        let (key, value) = line.split_once('=')?;
        (key.trim() == INCLUDE_KEY).then_some(value.trim())
    })
}

fn matched(pattern: &Path) -> Vec<PathBuf> {
    let mut listed = Vec::new();
    let mut candidates = vec![PathBuf::new()];
    for part in pattern.components() {
        let part = part.as_os_str();
        let is_glob = part
            .to_str()
            .is_some_and(|name| name.contains(GLOB_CHARACTERS));
        if is_glob || !listed.is_empty() {
            listed.extend_from_slice(&candidates);
        }
        candidates = if is_glob {
            candidates
                .iter()
                .flat_map(|folder| entries_matching(folder, part.as_bytes()))
                .collect()
        } else {
            candidates
                .into_iter()
                .map(|candidate| candidate.join(part))
                .collect()
        };
    }
    listed.extend(candidates);
    listed
}

fn entries_matching(folder: &Path, pattern: &[u8]) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.as_bytes();
            let hidden = name.starts_with(HIDDEN_START) && !pattern.starts_with(HIDDEN_START);
            !hidden && name_matches(pattern, name)
        })
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    entries
}

fn name_matches(pattern: &[u8], name: &[u8]) -> bool {
    let Some((&first, rest)) = pattern.split_first() else {
        return name.is_empty();
    };
    match first {
        b'*' => (0..=name.len()).any(|skipped| name_matches(rest, &name[skipped..])),
        b'?' => name
            .split_first()
            .is_some_and(|(_, name_rest)| name_matches(rest, name_rest)),
        b'[' => match CharacterSet::of(rest) {
            Some(set) => name.split_first().is_some_and(|(&byte, name_rest)| {
                set.contains(byte) && name_matches(set.after, name_rest)
            }),
            None => literal_matches(first, rest, name),
        },
        b'\\' if !rest.is_empty() => literal_matches(rest[0], &rest[1..], name),
        _ => literal_matches(first, rest, name),
    }
}

fn literal_matches(literal: u8, rest: &[u8], name: &[u8]) -> bool {
    name.split_first()
        .is_some_and(|(&byte, name_rest)| byte == literal && name_matches(rest, name_rest))
}

struct CharacterSet<'pattern> {
    members: &'pattern [u8],
    negated: bool,
    after: &'pattern [u8],
}

impl CharacterSet<'_> {
    fn of(pattern: &[u8]) -> Option<CharacterSet<'_>> {
        let (negated, body) = match pattern.split_first() {
            Some((b'!' | b'^', body)) => (true, body),
            _ => (false, pattern),
        };
        let close = body.iter().skip(1).position(|&byte| byte == b']')? + 1;
        Some(CharacterSet {
            members: &body[..close],
            negated,
            after: &body[close + 1..],
        })
    }

    fn contains(&self, byte: u8) -> bool {
        let mut members = self.members;
        let mut found = false;
        while let Some((&first, rest)) = members.split_first() {
            if let [b'-', last, after @ ..] = rest {
                found |= (first..=*last).contains(&byte);
                members = after;
            } else {
                found |= first == byte;
                members = rest;
            }
        }
        found != self.negated
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    #[test]
    fn the_config_files_are_pacman_conf_and_everything_it_includes() {
        let root = env::temp_dir().join(format!("smoothie-pacman-{}-conf", process::id()));
        let drop_ins = root.join("pacman.d");
        fs::create_dir_all(&drop_ins).unwrap();
        let conf = root.join("pacman.conf");
        let mirrors = root.join("mirrorlist");
        fs::write(
            &conf,
            format!(
                "[options]\n# Include = {}/ignored\n[core]\nInclude = {}\n[extra]\nInclude={} # all\n\
                 Include = {}\n",
                root.display(),
                mirrors.display(),
                mirrors.display(),
                drop_ins.join("*.conf").display(),
            ),
        )
        .unwrap();
        fs::write(&mirrors, "Server = https://example.com/$repo\n").unwrap();
        let local = drop_ins.join("local.conf");
        let nested = root.join("nested.conf");
        fs::write(&local, format!("[local]\nInclude = {}\n", nested.display())).unwrap();
        for not_included in ["mirrorlist", "local.conf.pacnew", ".hidden.conf"] {
            fs::write(drop_ins.join(not_included), "").unwrap();
        }
        fs::create_dir_all(drop_ins.join("stamps")).unwrap();
        let files = config_files(&conf);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(files, [conf, mirrors, drop_ins, local, nested]);
    }

    #[test]
    fn packages_are_ignored_by_name_pattern_or_group() {
        let ignored = Ignored::of(&["libcamera", "linux*"], &["kde-*"]);
        assert!(ignored.covers("libcamera", []));
        assert!(!ignored.covers("libcamera-ipa", []));
        assert!(ignored.covers("linux-headers", []));
        assert!(ignored.covers("kate", ["kde-applications", "kde-utilities"]));
        assert!(!ignored.covers("gedit", ["gnome-extra"]));
        assert!(!Ignored::default().covers("libcamera", ["kde-applications"]));
    }

    #[test]
    fn a_glob_in_a_folder_part_lists_every_folder_it_passes() {
        let root = env::temp_dir().join(format!("smoothie-pacman-{}-folder-glob", process::id()));
        let first = root.join("repo-a");
        let second = root.join("repo-b");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::create_dir_all(root.join("repo-x")).unwrap();
        let conf = root.join("pacman.conf");
        fs::write(
            &conf,
            format!("Include = {}\n", root.join("repo-[!x-z]/*.co?f").display()),
        )
        .unwrap();
        let included = first.join("x.conf");
        fs::write(&included, "").unwrap();
        fs::write(second.join("x.txt"), "").unwrap();
        let files = config_files(&conf);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(files, [conf, root, first, second, included]);
    }
}
