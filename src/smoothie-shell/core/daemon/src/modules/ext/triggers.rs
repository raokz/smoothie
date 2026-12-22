use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use crate::util::inotify::{Event, Happened, Inotify, Watch, dir_changes};

use super::manifest::Manifest;

pub(super) struct Triggers {
    watched: Option<Watched>,
}

struct Watched {
    id: String,
    inotify: Inotify,
    folders: Mutex<HashMap<i32, PathBuf>>,
}

impl Triggers {
    pub(super) fn watching(manifest: &Manifest) -> Triggers {
        if manifest.triggers.is_empty() {
            return Triggers { watched: None };
        }
        match Inotify::new() {
            Ok(inotify) => {
                let watched = Watched {
                    id: manifest.id.clone(),
                    inotify,
                    folders: Mutex::new(HashMap::new()),
                };
                for folder in &manifest.triggers {
                    watched.watch(folder.clone());
                }
                Triggers {
                    watched: Some(watched),
                }
            }
            Err(error) => {
                log::warn!("extension {} wakes only on a command: {error}", manifest.id);
                Triggers { watched: None }
            }
        }
    }

    pub(super) async fn fired(&self) {
        let Some(watched) = &self.watched else {
            return std::future::pending().await;
        };
        loop {
            match watched.inotify.events().await {
                Ok(events) => {
                    let mut changed = false;
                    for event in &events {
                        changed |= watched.heard(event);
                    }
                    if changed {
                        return;
                    }
                }
                Err(error) => {
                    log::warn!(
                        "extension {} wakes only on a command now: {error}",
                        watched.id
                    );
                    return std::future::pending().await;
                }
            }
        }
    }
}

impl Watched {
    fn watch(&self, folder: PathBuf) {
        let added =
            fs::create_dir_all(&folder).and_then(|()| self.inotify.add(&folder, watched_changes()));
        match added {
            Ok(wd) => {
                self.folders
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(wd, folder);
            }
            Err(error) => log::warn!(
                "extension {} can't watch {}: {error}",
                self.id,
                folder.display()
            ),
        }
    }

    fn heard(&self, event: &Event) -> bool {
        if event.flags.contains(Happened::MOVE_SELF) {
            self.inotify.remove(event.wd);
            return false;
        }
        if event.flags.contains(Happened::IGNORED) {
            let gone = self
                .folders
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&event.wd);
            if let Some(folder) = gone {
                self.watch(folder);
            }
            return false;
        }
        !event.flags.contains(Happened::DELETE_SELF)
    }
}

fn watched_changes() -> Watch {
    dir_changes() | Watch::DELETE_SELF | Watch::MOVE_SELF
}
