use serde_json::Value;
use serde_json::json;
use toml_edit::DocumentMut;
use toml_edit::TomlError;

use super::Change;
use super::PackageRow;
use super::Reason;
use crate::plan::curated_texts;

const SERVICE_TABLE: &str = "service";

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Services {
    pub(super) start: Vec<String>,
    pub(super) join: Vec<String>,
}

impl Services {
    #[must_use]
    pub(super) fn planned(change: &Change, rows: &[PackageRow]) -> Services {
        if change.removes() {
            return Services::default();
        }
        let targets: Vec<&str> = rows
            .iter()
            .filter(|row| row.reason == Reason::Target)
            .map(|row| row.name.as_str())
            .collect();
        Services::of(&targets)
    }

    #[must_use]
    fn of(packages: &[&str]) -> Services {
        let mut services = Services::default();
        for (path, text) in curated_texts() {
            match listed(&text, packages) {
                Ok(found) => services.add(found),
                Err(error) => log::warn!("reading {}: {error}", path.display()),
            }
        }
        services
    }

    pub(super) fn to_json(&self) -> Value {
        json!({"start": self.start, "join": self.join})
    }

    fn add(&mut self, other: Services) {
        extend_unique(&mut self.start, other.start);
        extend_unique(&mut self.join, other.join);
    }
}

fn extend_unique(into: &mut Vec<String>, names: Vec<String>) {
    for name in names {
        if !into.contains(&name) {
            into.push(name);
        }
    }
}

fn listed(text: &str, packages: &[&str]) -> Result<Services, TomlError> {
    let document: DocumentMut = text.parse()?;
    let mut services = Services::default();
    for table in document
        .get(SERVICE_TABLE)
        .and_then(|item| item.as_array_of_tables())
        .into_iter()
        .flatten()
    {
        let Some(package) = table.get("package").and_then(|item| item.as_str()) else {
            continue;
        };
        if !packages.contains(&package) {
            continue;
        }
        extend_unique(&mut services.start, names_under(table, "start"));
        extend_unique(&mut services.join, names_under(table, "join"));
    }
    Ok(services)
}

fn names_under(table: &toml_edit::Table, key: &str) -> Vec<String> {
    table
        .get(key)
        .and_then(|item| item.as_array())
        .into_iter()
        .flatten()
        .filter_map(|name| name.as_str())
        .filter(|name| !name.is_empty())
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::listed;

    #[test]
    fn a_target_package_brings_the_services_and_groups_its_service_tables_name() {
        let text = r#"
[[service]]
package = "nordvpn-bin"
start = ["nordvpnd.service", ""]
join = ["nordvpn"]

[[service]]
package = "cloudflare-warp-bin"
start = ["warp-svc.service", "nordvpnd.service"]

[[service]]
package = "other"
start = ["other.service"]
"#;
        let targets = ["nordvpn-bin", "cloudflare-warp-bin"];
        let found = listed(text, &targets).unwrap();
        assert_eq!(found.start, ["nordvpnd.service", "warp-svc.service"]);
        assert_eq!(found.join, ["nordvpn"]);
        assert!(listed(text, &["gimp"]).unwrap().start.is_empty());
        assert!(
            listed("[[service]]\npackage = 1\n", &targets)
                .unwrap()
                .start
                .is_empty()
        );
        assert!(listed("[[service", &targets).is_err());
    }
}
