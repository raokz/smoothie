use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use toml_edit::DocumentMut;

use super::editing::{Entry, update_table};
use super::types::SettingsError;

#[must_use]
pub fn read_id_set(settings: &Path, table: &str, key: &str) -> BTreeSet<String> {
    let Ok(text) = fs::read_to_string(settings) else {
        return BTreeSet::new();
    };
    let Ok(document) = text.parse::<DocumentMut>() else {
        log::warn!(
            "{} isn't TOML: [{table}] {key} reads empty",
            settings.display()
        );
        return BTreeSet::new();
    };
    document
        .get(table)
        .and_then(|table| table.get(key))
        .and_then(toml_edit::Item::as_array)
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(str::to_string))
        .collect()
}

pub fn write_id_set(
    settings: &Path,
    table: &str,
    key: &str,
    ids: &BTreeSet<String>,
) -> Result<(), SettingsError> {
    if read_id_set(settings, table, key) == *ids {
        return Ok(());
    }
    let entry = Entry::Texts(ids.iter().cloned().collect());
    update_table(settings, table, &[(key, entry)]).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unchanged_set_is_not_written() {
        let folder = std::env::temp_dir().join(format!("id-set-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let settings = folder.join("settings.toml");
        write_id_set(&settings, "extensions", "off", &BTreeSet::new()).unwrap();
        let untouched = !settings.exists();
        let ids = BTreeSet::from(["notes".to_string()]);
        write_id_set(&settings, "extensions", "off", &ids).unwrap();
        let read_back = read_id_set(&settings, "extensions", "off");
        fs::remove_dir_all(&folder).unwrap();
        assert!(untouched);
        assert_eq!(read_back, ids);
    }
}
