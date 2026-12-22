use std::fs;
use std::fs::File;
use std::io;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use std::time::Instant;

use smoothie_fetch::http::HttpErr;
use smoothie_fetch::http::Request;
use smoothie_pacman::SYNC_FOLDER;
use thiserror::Error;

use crate::pacman::LISTS_CHANGED_FILE;
use crate::pacman::PACMAN_DB_FOLDER;
use crate::pacman::SyncDb;
use crate::pacman::SyncDbError;

const DB_FOLDER: &str = "smoothie/store";
const LOCAL_FOLDER: &str = "local";
const DB_SUFFIX: &str = ".db";
const PART_EXTENSION: &str = "db.part";
const AGENT: &str = "smoothie-store/1.0";
const DOWNLOAD_WITHIN: Duration = Duration::from_mins(3);
const STALL_TIME: Duration = Duration::from_secs(20);
const MAX_DB_BYTES: u64 = 64 * 1024 * 1024;
const NOT_MODIFIED: u16 = 304;
const FRESH_FOR: Duration = Duration::from_mins(5);
const SERVERS_TRIED: usize = 3;

#[derive(Debug, Error)]
pub(crate) enum SyncError {
    #[error("{doing} {}: {source}", path.display())]
    Io {
        doing: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    #[error("pacman's settings name no Server for {repo}")]
    NoServer { repo: String },
    #[error("reading pacman's repositories: {0}")]
    Repos(io::Error),
    #[error("offline")]
    Offline,
    #[error("downloading {repo}{DB_SUFFIX}: {source}")]
    Download { repo: String, source: HttpErr },
    #[error("what was downloaded is no package list: {0}")]
    NotAList(SyncDbError),
}

pub(crate) struct PrivateSync {
    db_path: PathBuf,
    refreshed_at: Option<Instant>,
}

impl PrivateSync {
    #[must_use]
    pub(crate) fn in_cache() -> PrivateSync {
        PrivateSync {
            db_path: super::user_folder("XDG_CACHE_HOME", ".cache").join(DB_FOLDER),
            refreshed_at: None,
        }
    }

    #[must_use]
    pub(crate) fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub(crate) fn linked_to_local(&self) -> Result<(), SyncError> {
        let link = self.db_path.join(LOCAL_FOLDER);
        let local = Path::new(PACMAN_DB_FOLDER).join(LOCAL_FOLDER);
        if fs::read_link(&link).is_ok_and(|target| target == local) {
            return Ok(());
        }
        fs::create_dir_all(&self.db_path).map_err(failed("making", &self.db_path))?;
        if fs::symlink_metadata(&link).is_ok() {
            fs::remove_file(&link).map_err(failed("replacing", &link))?;
        }
        symlink(&local, &link).map_err(failed("linking", &link))
    }

    pub(crate) fn refreshed(&mut self) -> Result<(), SyncError> {
        if self.refreshed_at.is_some_and(|at| at.elapsed() < FRESH_FOR) {
            return Ok(());
        }
        let sync = self.db_path.join(SYNC_FOLDER);
        fs::create_dir_all(&sync).map_err(failed("making", &sync))?;
        let _only_one_process_downloads = locked(&sync)?;
        self.linked_to_local()?;
        let repos = smoothie_pacman::configured_repos().map_err(SyncError::Repos)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(failed("starting downloads into", &sync))?;
        let mut changed = false;
        let mut outcome = Ok(());
        for repo in &repos {
            let copy = smoothie_pacman::db_file(&sync, repo);
            let downloaded = smoothie_pacman::repo_servers(repo)
                .map_err(SyncError::Repos)
                .and_then(|servers| {
                    first_that_answers(repo, &servers, |server| {
                        let url = repo_db_url(server, repo);
                        runtime.block_on(downloaded_if_changed(repo, &url, &copy))
                    })
                });
            match downloaded {
                Ok(new) => changed |= new,
                Err(error) => {
                    outcome = Err(error);
                    break;
                }
            }
        }
        if changed {
            let notice = self.db_path.join(LISTS_CHANGED_FILE);
            fs::write(&notice, "").map_err(failed("writing", &notice))?;
        }
        outcome?;
        self.refreshed_at = Some(Instant::now());
        Ok(())
    }
}

fn locked(folder: &Path) -> Result<File, SyncError> {
    let file = File::open(folder).map_err(failed("opening", folder))?;
    file.lock().map_err(failed("locking", folder))?;
    Ok(file)
}

fn failed(doing: &'static str, path: &Path) -> impl Fn(io::Error) -> SyncError {
    let path = path.to_path_buf();
    move |source| SyncError::Io {
        doing,
        path: path.clone(),
        source,
    }
}

fn first_that_answers(
    repo: &str,
    servers: &[String],
    mut download: impl FnMut(&str) -> Result<bool, SyncError>,
) -> Result<bool, SyncError> {
    let mut offline = None;
    let mut refused = None;
    for server in servers.iter().take(SERVERS_TRIED) {
        match download(server) {
            Ok(changed) => return Ok(changed),
            Err(SyncError::Offline) => offline = Some(SyncError::Offline),
            Err(error @ (SyncError::Download { .. } | SyncError::NotAList(_))) => {
                log::info!("{server}: {error}");
                refused = Some(error);
            }
            Err(error) => return Err(error),
        }
    }
    Err(refused.or(offline).unwrap_or_else(|| SyncError::NoServer {
        repo: repo.to_string(),
    }))
}

fn repo_db_url(server: &str, repo: &str) -> String {
    format!("{}/{repo}{DB_SUFFIX}", server.trim_end_matches('/'))
}

async fn downloaded_if_changed(repo: &str, url: &str, copy: &Path) -> Result<bool, SyncError> {
    let part = copy.with_extension(PART_EXTENSION);
    let saved = Request::new(url, AGENT)
        .within(DOWNLOAD_WITHIN)
        .given_up_when_stalled_for(STALL_TIME)
        .up_to(MAX_DB_BYTES)
        .unless_unchanged_since(copy)
        .save(&part)
        .await;
    match saved {
        Ok(()) => moved_in_if_a_list(repo, &part, copy).map(|()| true),
        Err(HttpErr::Status(NOT_MODIFIED)) => Ok(false),
        Err(HttpErr::Offline(_)) => Err(SyncError::Offline),
        Err(source) => Err(SyncError::Download {
            repo: repo.to_string(),
            source,
        }),
    }
}

fn moved_in_if_a_list(repo: &str, part: &Path, copy: &Path) -> Result<(), SyncError> {
    SyncDb::read(part, repo).map_err(SyncError::NotAList)?;
    fs::rename(part, copy).map_err(failed("moving in", copy))
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    fn refused() -> SyncError {
        SyncError::Download {
            repo: "extra".to_string(),
            source: HttpErr::Status(404),
        }
    }

    #[test]
    fn a_server_that_fails_gives_way_to_the_next() {
        let servers = ["dead", "gone", "good", "never"].map(String::from);
        let mut asked = Vec::new();
        let changed = first_that_answers("extra", &servers, |server| {
            asked.push(server.to_string());
            match server {
                "dead" => Err(SyncError::Offline),
                "gone" => Err(refused()),
                _ => Ok(true),
            }
        });
        assert!(changed.unwrap());
        assert_eq!(asked, ["dead", "gone", "good"]);
    }

    #[test]
    fn only_servers_that_all_stay_silent_mean_offline() {
        let servers = ["one", "two"].map(String::from);
        let silent = first_that_answers("extra", &servers, |_| Err(SyncError::Offline));
        assert!(matches!(silent, Err(SyncError::Offline)));
        let one_answered = first_that_answers("extra", &servers, |server| {
            Err(if server == "one" {
                refused()
            } else {
                SyncError::Offline
            })
        });
        assert!(matches!(one_answered, Err(SyncError::Download { .. })));
        let none = first_that_answers("extra", &[], |_| Ok(true));
        assert!(matches!(none, Err(SyncError::NoServer { .. })));
    }

    #[test]
    fn a_sign_in_page_never_replaces_a_list() {
        let folder = env::temp_dir().join(format!("smoothie-store-sign-in-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        let copy = smoothie_pacman::db_file(&folder, "extra");
        let part = copy.with_extension(PART_EXTENSION);
        fs::write(&copy, "the list from before").unwrap();
        fs::write(&part, "<html>Sign in to the Wi-Fi</html>").unwrap();
        let moved = moved_in_if_a_list("extra", &part, &copy);
        let kept = fs::read_to_string(&copy).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        assert!(matches!(moved, Err(SyncError::NotAList(_))));
        assert_eq!(kept, "the list from before");
    }

    #[test]
    fn a_repos_db_is_beside_its_packages() {
        for server in [
            "https://mirror.example/extra/os/x86_64",
            "https://mirror.example/extra/os/x86_64/",
        ] {
            assert_eq!(
                repo_db_url(server, "extra"),
                "https://mirror.example/extra/os/x86_64/extra.db"
            );
        }
    }
}
