use std::collections::HashSet;

use smoothie_pacman::Bound;
use smoothie_pacman::Relation;

use super::super::pacman_print::Printed;
use super::change::Change;
use super::errors::ReplaceError;
use crate::pacman::PackageDbs;

#[derive(Clone, Copy, Debug)]
struct Party<'db> {
    name: &'db str,
    version: &'db str,
    provides: &'db str,
    conflicts: &'db str,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Builds {
    Nothing,
    FromAur,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Replaced {
    pub(super) names: Vec<String>,
    pub(super) installed_size: u64,
}

impl Replaced {
    pub(super) fn by(change: &Change, printed: &[Printed], dbs: &PackageDbs) -> Replaced {
        if !matches!(change, Change::InstallPackages(_)) {
            return Replaced::default();
        }
        let incoming: Vec<Party<'_>> =
            requested(change, printed, |name| dbs.installed(name).is_some())
                .filter_map(|package| dbs.available(&package.name))
                .map(|package| Party {
                    name: package.name,
                    version: package.version,
                    provides: package.provides,
                    conflicts: package.conflicts,
                })
                .collect();
        let changing: HashSet<&str> = printed
            .iter()
            .map(|package| package.name.as_str())
            .collect();
        let mut found = Replaced::default();
        for local in dbs.all_installed() {
            if changing.contains(local.name) {
                continue;
            }
            let there = Party {
                name: local.name,
                version: local.version,
                provides: local.provides,
                conflicts: local.conflicts,
            };
            if incoming
                .iter()
                .any(|new| new.conflicts_with(there) || there.conflicts_with(*new))
            {
                found.names.push(local.name.to_string());
                found.installed_size = found.installed_size.saturating_add(local.installed_size);
            }
        }
        found
    }

    pub(super) fn taken_from(&self, installed_delta: i64) -> i64 {
        installed_delta.saturating_sub(i64::try_from(self.installed_size).unwrap_or(i64::MAX))
    }

    pub(super) fn runs_with(&self, change: &Change, builds: Builds) -> Result<(), ReplaceError> {
        if self.names.is_empty() {
            return Ok(());
        }
        if builds == Builds::FromAur {
            return Err(ReplaceError::WithBuilds);
        }
        if change.ends_holds() {
            return Err(ReplaceError::EndingHolds);
        }
        Ok(())
    }
}

fn requested<'printed>(
    change: &Change,
    printed: &'printed [Printed],
    is_installed: impl Fn(&str) -> bool,
) -> impl Iterator<Item = &'printed Printed> {
    printed
        .iter()
        .filter(move |package| change.is_target(&package.name) || !is_installed(&package.name))
}

impl Party<'_> {
    fn conflicts_with(self, other: Party<'_>) -> bool {
        self.name != other.name
            && self
                .conflicts
                .lines()
                .map(Relation::of)
                .any(|conflict| matches_party(conflict, other))
    }
}

fn matches_party(relation: Relation<'_>, package: Party<'_>) -> bool {
    if package.name == relation.name && relation.allows(package.version) {
        return true;
    }
    package.provides.lines().map(Relation::of).any(|provided| {
        provided.name == relation.name
            && (relation.bound == Bound::Any
                || (provided.bound == Bound::Equal && relation.allows(provided.version)))
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const DRIVER: Party<'static> = Party {
        name: "libfprint-egismoc-sdcp",
        version: "1.94.9-1",
        provides: "libfprint\nlibfprint-2.so=2-64",
        conflicts: "libfprint",
    };
    const STOCK: Party<'static> = Party {
        name: "libfprint",
        version: "1.94.9-2",
        provides: "libfprint-2.so=2-64",
        conflicts: "",
    };

    fn printed(names: &[&str]) -> Vec<Printed> {
        names
            .iter()
            .map(|name| Printed {
                name: (*name).to_string(),
                version: "1.0-1".to_string(),
                repo: "extra".to_string(),
                download: 1_000,
            })
            .collect()
    }

    fn driver_install() -> Change {
        let asked = json!({"kind": "packages", "title": "Fingerprint driver",
                           "install": ["libfprint-egismoc-sdcp"]});
        Change::asked(&asked, None).unwrap()
    }

    fn replacing(names: &[&str]) -> Replaced {
        Replaced {
            names: names.iter().map(|name| (*name).to_string()).collect(),
            installed_size: 0,
        }
    }

    #[test]
    fn only_the_requested_packages_and_their_new_dependencies_can_replace() {
        let rows = printed(&["libfprint-egismoc-sdcp", "glibc", "libgusb", "openssl"]);
        let installed = ["glibc", "openssl", "libfprint"];
        let names: Vec<&str> =
            requested(&driver_install(), &rows, |name| installed.contains(&name))
                .map(|package| package.name.as_str())
                .collect();
        assert_eq!(names, ["libfprint-egismoc-sdcp", "libgusb"]);
    }

    #[test]
    fn a_replace_never_runs_with_aur_builds_or_ended_holds() {
        let install = driver_install();
        assert_eq!(
            replacing(&["libfprint"]).runs_with(&install, Builds::Nothing),
            Ok(())
        );
        assert_eq!(
            replacing(&["libfprint"]).runs_with(&install, Builds::FromAur),
            Err(ReplaceError::WithBuilds)
        );
        let anyway = Change::asked(
            &json!({"kind": "install_anyway", "id": "pkg:firefox"}),
            None,
        )
        .unwrap();
        assert_eq!(
            replacing(&["libfprint"]).runs_with(&anyway, Builds::Nothing),
            Err(ReplaceError::EndingHolds)
        );
        assert_eq!(replacing(&[]).runs_with(&anyway, Builds::FromAur), Ok(()));
    }

    #[test]
    fn a_driver_that_conflicts_with_the_stock_package_replaces_it_both_ways() {
        assert!(DRIVER.conflicts_with(STOCK));
        assert!(!STOCK.conflicts_with(DRIVER));
    }

    #[test]
    fn a_versioned_conflict_holds_only_inside_its_bound() {
        let older = Party {
            conflicts: "libfprint<1.90",
            ..DRIVER
        };
        assert!(!older.conflicts_with(STOCK));
        let newer = Party {
            conflicts: "libfprint>=1.94",
            ..DRIVER
        };
        assert!(newer.conflicts_with(STOCK));
    }

    #[test]
    fn a_conflict_with_a_provided_name_needs_a_version_only_when_it_names_one() {
        let by_library = Party {
            conflicts: "libfprint-2.so",
            ..DRIVER
        };
        assert!(by_library.conflicts_with(STOCK));
        let bounded = Party {
            conflicts: "libfprint-2.so>2-64",
            ..DRIVER
        };
        assert!(!bounded.conflicts_with(STOCK));
        let unversioned = Party {
            provides: "libfprint-2.so",
            ..STOCK
        };
        let exact = Party {
            conflicts: "libfprint-2.so=2-64",
            ..DRIVER
        };
        assert!(!exact.conflicts_with(unversioned));
    }

    #[test]
    fn a_package_never_conflicts_with_itself() {
        let own = Party {
            conflicts: "libfprint-egismoc-sdcp",
            ..DRIVER
        };
        assert!(!own.conflicts_with(DRIVER));
    }

    #[test]
    fn a_name_that_only_starts_the_same_is_no_conflict() {
        let near = Party {
            name: "libfprint-tod",
            provides: "",
            ..STOCK
        };
        assert!(!DRIVER.conflicts_with(near));
    }
}
