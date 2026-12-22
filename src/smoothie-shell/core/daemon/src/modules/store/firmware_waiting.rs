use std::future;
use std::io;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tokio::fs;
use tokio::sync::watch;
use tokio::sync::watch::error::RecvError;

use crate::module::Ctx;
use crate::util::state_file_watch::StateFileWatch;
use crate::util::xdg;

pub(super) const TOPIC: &str = "store.firmware_waiting";
const FOLDER: &str = "smoothie/store";
const FILE: &str = "firmware-waiting";

pub(super) struct WaitingMirror {
    folder: PathBuf,
    followed: watch::Receiver<bool>,
    file: Option<StateFileWatch>,
}

pub(super) enum Seen {
    Followed,
    FileChanged,
    FileWatchFailed(io::Error),
}

impl WaitingMirror {
    pub(super) async fn started(ctx: &Ctx) -> WaitingMirror {
        let followed = ctx
            .hub
            .subscribed(TOPIC)
            .expect("the module declares its topics before it runs");
        let mut mirror = WaitingMirror {
            folder: xdg::state().join(FOLDER),
            followed,
            file: None,
        };
        mirror.follow(ctx).await;
        mirror
    }

    pub(super) async fn next(&mut self) -> Result<Seen, RecvError> {
        tokio::select! {
            changed = self.followed.changed() => changed.map(|()| Seen::Followed),
            changed = file_changed(self.file.as_mut()) => Ok(match changed {
                Ok(()) => Seen::FileChanged,
                Err(error) => Seen::FileWatchFailed(error),
            }),
        }
    }

    pub(super) async fn mirror(&mut self, ctx: &Ctx, seen: Seen) {
        match seen {
            Seen::Followed => self.follow(ctx).await,
            Seen::FileChanged => self.publish(ctx).await,
            Seen::FileWatchFailed(error) => {
                log::warn!("store: waiting firmware updates are no longer followed: {error}");
                self.file = None;
            }
        }
    }

    async fn follow(&mut self, ctx: &Ctx) {
        if !*self.followed.borrow_and_update() {
            self.file = None;
            return;
        }
        if self.file.is_some() {
            return;
        }
        match StateFileWatch::new(self.folder.clone(), FILE) {
            Ok(file) => self.file = Some(file),
            Err(error) => {
                log::warn!("store: waiting firmware updates shown without changes: {error}");
            }
        }
        self.publish(ctx).await;
    }

    async fn publish(&self, ctx: &Ctx) {
        let count = count_in_file(&self.folder.join(FILE)).await;
        ctx.state(TOPIC, waiting(count));
    }
}

async fn file_changed(file: Option<&mut StateFileWatch>) -> io::Result<()> {
    match file {
        Some(file) => file.changed().await,
        None => future::pending().await,
    }
}

async fn count_in_file(path: &Path) -> u64 {
    match fs::read_to_string(path).await {
        Ok(text) => count_in(&text),
        Err(error) => {
            if error.kind() != ErrorKind::NotFound {
                log::info!("store: reading {}: {error}", path.display());
            }
            0
        }
    }
}

fn count_in(text: &str) -> u64 {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|told| told.get("count")?.as_u64())
        .unwrap_or_default()
}

fn waiting(count: u64) -> Value {
    json!({ "count": count })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_is_read_from_the_stores_file_and_anything_else_is_none() {
        assert_eq!(count_in(r#"{"count":2,"urgent":true}"#), 2);
        assert_eq!(count_in(r#"{"count":-1}"#), 0);
        assert_eq!(count_in("2"), 0);
        assert_eq!(count_in(""), 0);
    }
}
