use std::collections::BTreeSet;
use std::path::Path;

use crate::modules::theme::settings_file::SettingsError;
use crate::modules::theme::settings_file::read_id_set;
use crate::modules::theme::settings_file::write_id_set;

const TABLE: &str = "extensions";
const OFF: &str = "off";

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
}
