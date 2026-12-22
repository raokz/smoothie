use std::path::Path;
use std::sync::Arc;

use super::file_stamp::FileStamp;

#[derive(Debug, Default)]
pub(super) struct ConfiguredRepos {
    config: Vec<FileStamp>,
    pub(super) names: Vec<String>,
}

impl ConfiguredRepos {
    #[must_use]
    pub(super) fn read(kept: Option<Arc<ConfiguredRepos>>) -> Arc<ConfiguredRepos> {
        let config: Vec<FileStamp> =
            smoothie_pacman::config_files(Path::new(smoothie_pacman::PACMAN_CONF))
                .into_iter()
                .map(FileStamp::of)
                .collect();
        if let Some(kept) = kept.filter(|kept| kept.config == config) {
            return kept;
        }
        match smoothie_pacman::configured_repos() {
            Ok(names) => Arc::new(ConfiguredRepos { config, names }),
            Err(error) => {
                log::warn!("drivers: listing pacman's repositories: {error}");
                Arc::default()
            }
        }
    }

    #[cfg(test)]
    #[must_use]
    pub(super) fn named(names: Vec<String>) -> Arc<ConfiguredRepos> {
        Arc::new(ConfiguredRepos {
            config: Vec::new(),
            names,
        })
    }
}
