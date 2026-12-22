use super::icon_file::IconFolders;
use crate::util::desktop::Entry;

const SMOOTHIE_APP_ID_PREFIX: &str = "com.smoothielinux.";
const SMOOTHIE_PROGRAM_PREFIX: &str = "smoothie-";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AppIdentity {
    pub name: String,
    pub smoothie: bool,
    pub class_hint: String,
    pub classes: Vec<String>,
    pub icon_path: Option<String>,
}

impl AppIdentity {
    #[must_use]
    pub(super) fn of(entry: &Entry, icons: &IconFolders) -> AppIdentity {
        let classes = entry.window_classes();
        AppIdentity {
            name: entry.name.clone(),
            smoothie: is_smoothie(entry),
            class_hint: classes.first().cloned().unwrap_or_default(),
            classes,
            icon_path: entry
                .icon
                .as_deref()
                .and_then(|icon| icons.file_for(icon))
                .map(|path| path.to_string_lossy().into_owned()),
        }
    }
}

fn is_smoothie(entry: &Entry) -> bool {
    let program = entry.executable.rsplit('/').next().unwrap_or_default();
    entry.id.starts_with(SMOOTHIE_APP_ID_PREFIX)
        || entry
            .wm_class
            .as_deref()
            .is_some_and(|class| class.starts_with(SMOOTHIE_APP_ID_PREFIX))
        || program.starts_with(SMOOTHIE_PROGRAM_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, executable: &str, wm_class: Option<&str>) -> Entry {
        Entry {
            id: id.into(),
            name: "Name".into(),
            executable: executable.into(),
            wm_class: wm_class.map(String::from),
            ..Entry::default()
        }
    }

    #[test]
    fn our_own_windows_are_found_by_id_class_or_program() {
        assert!(is_smoothie(&entry(
            "com.smoothielinux.settings.desktop",
            "/usr/bin/x",
            None
        )));
        assert!(is_smoothie(&entry(
            "files.desktop",
            "/usr/bin/x",
            Some("com.smoothielinux.files")
        )));
        assert!(is_smoothie(&entry(
            "files.desktop",
            "/home/u/bin/smoothie-ui",
            None
        )));
        assert!(!is_smoothie(&entry(
            "zen.desktop",
            "/opt/zen-browser-bin/zen-bin",
            Some("zen")
        )));
    }

    #[test]
    fn the_class_hint_is_the_startup_class_else_the_id() {
        let icons = IconFolders::of_user();
        let named = AppIdentity::of(&entry("zen.desktop", "/opt/z/zen-bin", Some("Zen")), &icons);
        assert_eq!(named.class_hint, "zen");
        let guessed = AppIdentity::of(
            &entry("com.mitchellh.ghostty.desktop", "/usr/bin/ghostty", None),
            &icons,
        );
        assert_eq!(guessed.class_hint, "com.mitchellh.ghostty");
        assert!(guessed.classes.contains(&"ghostty".to_string()));
    }
}
