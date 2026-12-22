use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

use super::file_stamp::FileStamp;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct RepoPackages {
    stamps: Vec<FileStamp>,
    wanted: BTreeSet<String>,
    versions: HashMap<String, String>,
}

impl RepoPackages {
    #[must_use]
    pub(super) fn read(
        sync_folder: &Path,
        repos: &[String],
        wanted: BTreeSet<String>,
        kept: Option<Arc<RepoPackages>>,
    ) -> Arc<RepoPackages> {
        if wanted.is_empty() {
            return Arc::default();
        }
        let stamps: Vec<FileStamp> = repos
            .iter()
            .map(|repo| FileStamp::of(smoothie_pacman::db_file(sync_folder, repo)))
            .collect();
        if let Some(kept) = kept.filter(|kept| kept.stamps == stamps && kept.wanted == wanted) {
            return kept;
        }
        let mut versions = HashMap::new();
        for stamp in &stamps {
            match smoothie_pacman::versions_in(stamp.path(), &|name: &str| wanted.contains(name)) {
                Ok(found) => {
                    for (name, version) in found {
                        versions.entry(name).or_insert(version);
                    }
                }
                Err(error) if error.is_missing_file() => {}
                Err(error) => log::warn!("drivers: {error}"),
            }
        }
        Arc::new(RepoPackages {
            stamps,
            wanted,
            versions,
        })
    }

    #[must_use]
    pub(super) fn has(&self, name: &str) -> bool {
        self.versions.contains_key(name)
    }

    #[must_use]
    pub(super) fn version(&self, name: &str) -> Option<&str> {
        self.versions.get(name).map(String::as_str)
    }
}
