use std::path::{Path, PathBuf};
use std::sync::Arc;

use smoothie_driver_catalog::Copies;

use super::configured_repos::ConfiguredRepos;
use crate::util;
use crate::util::installed_package;
use crate::util::xdg;

const STATE_FOLDER: &str = "var/lib/smoothie-drivers";
const OFFERED_RECORD: &str = "smoothie/drivers-offered";
#[cfg(test)]
const TEST_STATE_HOME: &str = "home/.local/state";
#[cfg(test)]
const TEST_SHARE: &str = "usr/share/smoothie";
#[cfg(test)]
const TEST_REPOS: [&str; 2] = ["core", "extra"];

#[derive(Clone, Debug)]
enum RepoList {
    Configured,
    #[cfg(test)]
    Named(Vec<String>),
}

#[derive(Clone, Debug)]
pub(super) struct Places {
    root: PathBuf,
    pacman_db: PathBuf,
    repos: RepoList,
    fetched_catalog: Option<PathBuf>,
    shipped_catalog: PathBuf,
    offered_record: PathBuf,
}

impl Places {
    #[must_use]
    pub(super) fn from_env() -> Places {
        let root = util::system_root();
        let pacman_db = installed_package::pacman_database(&root);
        Places {
            root,
            pacman_db,
            repos: RepoList::Configured,
            fetched_catalog: smoothie_driver_catalog::fetched_file(),
            shipped_catalog: smoothie_driver_catalog::shipped_file(),
            offered_record: xdg::state().join(OFFERED_RECORD),
        }
    }

    #[cfg(test)]
    #[must_use]
    pub(super) fn under(root: PathBuf) -> Places {
        let pacman_db = root.join(installed_package::PACMAN_DATABASE);
        Places {
            fetched_catalog: Some(smoothie_driver_catalog::fetched_file_in(
                &root.join(TEST_STATE_HOME),
            )),
            shipped_catalog: smoothie_driver_catalog::shipped_file_in(&root.join(TEST_SHARE)),
            offered_record: root.join(TEST_STATE_HOME).join(OFFERED_RECORD),
            repos: RepoList::Named(TEST_REPOS.map(String::from).to_vec()),
            root,
            pacman_db,
        }
    }

    #[must_use]
    pub(super) fn system(&self, absolute: &str) -> PathBuf {
        self.root.join(absolute.trim_start_matches('/'))
    }

    #[must_use]
    pub(super) fn pacman_db(&self) -> &Path {
        &self.pacman_db
    }

    #[must_use]
    pub(super) fn pacman_local(&self) -> PathBuf {
        installed_package::local_database(&self.pacman_db)
    }

    #[must_use]
    pub(super) fn pacman_sync(&self) -> PathBuf {
        self.pacman_db.join(smoothie_pacman::SYNC_FOLDER)
    }

    #[must_use]
    pub(super) fn repos(&self, kept: Option<Arc<ConfiguredRepos>>) -> Arc<ConfiguredRepos> {
        match &self.repos {
            RepoList::Configured => ConfiguredRepos::read(kept),
            #[cfg(test)]
            RepoList::Named(names) => ConfiguredRepos::named(names.clone()),
        }
    }

    #[must_use]
    pub(super) fn state_folder(&self) -> PathBuf {
        self.root.join(STATE_FOLDER)
    }

    #[must_use]
    pub(super) fn catalogs(&self) -> Copies<'_> {
        Copies {
            fetched: self.fetched_catalog.as_deref(),
            shipped: &self.shipped_catalog,
        }
    }

    #[must_use]
    pub(super) fn offered_record(&self) -> &Path {
        &self.offered_record
    }

    #[must_use]
    pub(super) fn fetched_catalog_folder(&self) -> Option<PathBuf> {
        self.fetched_catalog
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
    }
}
