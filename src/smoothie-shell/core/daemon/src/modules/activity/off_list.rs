use std::collections::BTreeSet;
use std::path::Path;

use crate::modules::theme::settings_file::SettingsError;
use crate::modules::theme::settings_file::read_id_set;
use crate::modules::theme::settings_file::write_id_set;

const TABLE: &str = "features";
const OFF: &str = "off";
const INSTANCE_SEPARATOR: char = '/';

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct OffList(BTreeSet<String>);

impl OffList {
    #[must_use]
    pub(super) fn read(settings: &Path) -> OffList {
        OffList(read_id_set(settings, TABLE, OFF))
    }

    pub(super) fn write(&self, settings: &Path) -> Result<(), SettingsError> {
        write_id_set(settings, TABLE, OFF, &self.0)
    }

    #[must_use]
    pub(super) fn is_off(&self, id: &str) -> bool {
        self.0.contains(id)
    }

    pub(super) fn set(&mut self, id: &str, on: bool) {
        if on {
            self.0.remove(id);
        } else {
            self.0.insert(id.to_string());
        }
    }

    #[must_use]
    pub(super) fn instances_off(&self, feature: &str) -> Vec<String> {
        self.0
            .iter()
            .filter_map(|entry| entry.split_once(INSTANCE_SEPARATOR))
            .filter(|(owner, _)| *owner == feature)
            .map(|(_, instance)| instance.to_string())
            .collect()
    }
}

#[must_use]
pub(super) fn instance_id(feature: &str, instance: &str) -> String {
    format!("{feature}{INSTANCE_SEPARATOR}{instance}")
}

#[must_use]
pub(super) fn split_instance(id: &str) -> (&str, Option<&str>) {
    match id.split_once(INSTANCE_SEPARATOR) {
        Some((feature, instance)) => (feature, Some(instance)),
        None => (id, None),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_off_list_survives_a_write_beside_other_tables() {
        let folder = std::env::temp_dir().join(format!("activity-off-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let settings = folder.join("settings.toml");
        fs::write(
            &settings,
            "[theme]\nscheme = \"dark\"\n\n[features]\noff = [\"nightlight\"]\n",
        )
        .unwrap();
        let mut off = OffList::read(&settings);
        assert!(off.is_off("nightlight"));
        off.set("nightlight", true);
        off.set("inbox/slack", false);
        off.write(&settings).unwrap();
        let text = fs::read_to_string(&settings).unwrap();
        let read_back = OffList::read(&settings);
        fs::remove_dir_all(&folder).unwrap();
        assert!(text.contains("scheme = \"dark\""));
        assert!(!read_back.is_off("nightlight"));
        assert_eq!(read_back.instances_off("inbox"), ["slack"]);
        assert_eq!(split_instance("inbox/slack"), ("inbox", Some("slack")));
    }
}
