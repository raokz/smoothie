use std::cell::RefCell;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use smoothie_store_catalog::IconHash;

const ICON_FOLDER: &str = "icons";

pub(crate) struct CachedIcons {
    images: PathBuf,
    names: HashSet<String>,
    shipped: PathBuf,
    shipped_names: HashSet<String>,
    missing: RefCell<Vec<IconHash>>,
}

#[must_use]
pub(crate) fn icon_path(images: &Path, icon: IconHash) -> PathBuf {
    images.join(ICON_FOLDER).join(icon.file_name())
}

impl CachedIcons {
    #[must_use]
    pub(crate) fn scanned(images: &Path, shipped: &Path) -> CachedIcons {
        CachedIcons {
            images: images.to_path_buf(),
            names: icon_names(images),
            shipped: shipped.to_path_buf(),
            shipped_names: icon_names(shipped),
            missing: RefCell::default(),
        }
    }

    #[must_use]
    pub(crate) fn url(&self, icon: Option<IconHash>) -> String {
        let Some(icon) = icon else {
            return String::new();
        };
        let name = icon.file_name();
        let folder = if self.names.contains(&name) {
            &self.images
        } else if self.shipped_names.contains(&name) {
            &self.shipped
        } else {
            self.missing.borrow_mut().push(icon);
            return String::new();
        };
        format!("file://{}", icon_path(folder, icon).display())
    }

    #[must_use]
    pub(crate) fn take_missing(&self) -> Vec<IconHash> {
        self.missing.take()
    }

    pub(crate) fn landed(&mut self, icon: IconHash) {
        self.names.insert(icon.file_name());
    }
}

fn icon_names(folder: &Path) -> HashSet<String> {
    fs::read_dir(folder.join(ICON_FOLDER))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_lives_under_icons_named_by_its_hash() {
        let icon = IconHash::of_png(b"png");
        let path = icon_path(Path::new("/cache/smoothie/store/images"), icon);
        assert_eq!(
            path,
            PathBuf::from(format!("/cache/smoothie/store/images/icons/{icon}.png"))
        );
    }

    #[test]
    fn a_missing_icon_shows_nothing_until_it_lands() {
        let nowhere = Path::new("/nonexistent/images");
        let mut icons = CachedIcons::scanned(nowhere, nowhere);
        let icon = IconHash::of_png(b"png");
        assert_eq!(icons.url(Some(icon)), "");
        assert_eq!(icons.take_missing(), vec![icon]);
        icons.landed(icon);
        assert!(
            icons
                .url(Some(icon))
                .ends_with(&format!("icons/{icon}.png"))
        );
        assert!(icons.take_missing().is_empty());
    }
}
