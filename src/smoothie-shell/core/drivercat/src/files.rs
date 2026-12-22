use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;

use crate::catalog::DriverCatalog;
use crate::catalog::LenientCatalog;

pub const PUBLISHED_NAME: &str = "drivers-v1.toml";
pub const DRIVERS_URL: &str =
    "https://github.com/raokz/smoothie-store-data/releases/download/catalog/drivers-v1.toml";

const SHIPPED_FILE: &str = "store/drivers.toml";
const FETCHED_FOLDER: &str = "smoothie/store";
const STATE_HOME: &str = "XDG_STATE_HOME";
const HOME: &str = "HOME";
const STATE_UNDER_HOME: &str = ".local/state";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Copies<'path> {
    pub fetched: Option<&'path Path>,
    pub shipped: &'path Path,
}

#[must_use]
pub fn shipped_file() -> PathBuf {
    shipped_file_in(&smoothie_prefix::share())
}

#[must_use]
pub fn shipped_file_in(share: &Path) -> PathBuf {
    share.join(SHIPPED_FILE)
}

#[must_use]
pub fn fetched_file() -> Option<PathBuf> {
    state_home().map(|state_home| fetched_file_in(&state_home))
}

#[must_use]
pub fn fetched_file_in(state_home: &Path) -> PathBuf {
    state_home.join(FETCHED_FOLDER).join(PUBLISHED_NAME)
}

#[must_use]
pub fn newest_valid(copies: Copies<'_>) -> Option<LenientCatalog> {
    let mut newest: Option<LenientCatalog> = None;
    for file in copies.fetched.into_iter().chain([copies.shipped]) {
        let Some(read) = valid(file) else {
            continue;
        };
        if newest
            .as_ref()
            .is_none_or(|best| read.catalog.serial > best.catalog.serial)
        {
            newest = Some(read);
        }
    }
    newest
}

fn valid(file: &Path) -> Option<LenientCatalog> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return None,
        Err(error) => {
            log::warn!("reading the driver catalog {}: {error}", file.display());
            return None;
        }
    };
    match DriverCatalog::lenient(&text) {
        Ok(read) => Some(read),
        Err(error) => {
            log::warn!(
                "passing over the driver catalog {}: {error}",
                file.display()
            );
            None
        }
    }
}

fn state_home() -> Option<PathBuf> {
    let absolute = |name: &str| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    absolute(STATE_HOME).or_else(|| absolute(HOME).map(|home| home.join(STATE_UNDER_HOME)))
}
