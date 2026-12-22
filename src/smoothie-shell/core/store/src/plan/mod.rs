mod news;
mod pacman_print;
mod planner;
mod private_sync;

use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;

pub(crate) use news::mark_read;
pub(crate) use planner::Change;
pub(crate) use planner::KeptPlans;
pub(crate) use planner::Planned;
pub(crate) use planner::Planner;
pub(crate) use private_sync::PrivateSync;
pub(crate) use private_sync::SyncError;

const CURATED_FOLDER: &str = "store/curated";
const CURATED_EXTENSION: &str = "toml";

pub(crate) fn curated_texts() -> Vec<(PathBuf, String)> {
    let folder = smoothie_prefix::share().join(CURATED_FOLDER);
    let entries = match fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            log::warn!("reading {}: {error}", folder.display());
            return Vec::new();
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == CURATED_EXTENSION)
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| match fs::read_to_string(&path) {
            Ok(text) => Some((path, text)),
            Err(error) => {
                log::warn!("reading {}: {error}", path.display());
                None
            }
        })
        .collect()
}

pub(crate) fn user_folder(variable: &str, under_home: &str) -> PathBuf {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(under_home))
}
