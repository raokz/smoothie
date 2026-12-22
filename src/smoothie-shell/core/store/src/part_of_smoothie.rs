use std::collections::HashMap;
use std::collections::HashSet;
use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;

const LISTED_FILE: &str = "smoothie/store/part-of-smoothie";
const REMOVED_FILE: &str = "/var/lib/smoothie-store/removed";
const OPTIONAL_MARK: &str = "optional";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Listing {
    Kept,
    Optional,
}

#[derive(Default)]
pub(crate) struct PartOfSmoothie {
    listed: HashMap<String, Listing>,
    removed: HashSet<String>,
}

impl PartOfSmoothie {
    #[must_use]
    pub(crate) fn read() -> PartOfSmoothie {
        let state_home = env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| {
                PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
            });
        PartOfSmoothie::parsed(
            &text_or_empty(&state_home.join(LISTED_FILE)),
            &text_or_empty(Path::new(REMOVED_FILE)),
        )
    }

    fn parsed(listed: &str, removed: &str) -> PartOfSmoothie {
        let listed = listed
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let name = words.next()?;
                let listing = if words.next() == Some(OPTIONAL_MARK) {
                    Listing::Optional
                } else {
                    Listing::Kept
                };
                Some((name.to_string(), listing))
            })
            .collect();
        let removed = removed.split_whitespace().map(String::from).collect();
        PartOfSmoothie { listed, removed }
    }

    #[must_use]
    pub(crate) fn includes(&self, package: &str) -> bool {
        self.listed.contains_key(package) && !self.removed.contains(package)
    }

    #[must_use]
    pub(crate) fn lets_remove(&self, package: &str) -> bool {
        self.listed.get(package) != Some(&Listing::Kept)
    }
}

fn text_or_empty(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            log::warn!("reading {}: {error}", path.display());
            String::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_and_unlisted_packages_may_go_and_removed_ones_leave_smoothie() {
        let smoothie = PartOfSmoothie::parsed(
            "hyprland\nmpv optional\nzen-browser-bin optional\n",
            "mpv\n",
        );
        assert!(smoothie.includes("hyprland"));
        assert!(smoothie.includes("zen-browser-bin"));
        assert!(!smoothie.includes("mpv"));
        assert!(!smoothie.includes("firefox"));
        assert!(!smoothie.lets_remove("hyprland"));
        assert!(smoothie.lets_remove("zen-browser-bin"));
        assert!(smoothie.lets_remove("firefox"));
    }
}
