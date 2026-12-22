use std::future;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use tokio::task;
use tokio::time;

use crate::hub::Hub;
use crate::util;
use crate::util::installed_package;
use crate::util::state_file_watch::StateFileWatch;
use crate::util::user_manager::{CORE_UNIT, UserManager};

use super::manifest::{self, Manifest};
use super::running::Removed;

const QUIET: Duration = Duration::from_secs(2);
const PACMAN_LOCK: &str = "db.lck";
const STORE: &str = "store";
const STORE_JOB: &str = "store.job";
const BACKEND: &str = "backend";
const BACKEND_READY: &str = "ready";
const JOB_ENDED: &str = "ended";

struct Changes {
    folder: StateFileWatch,
    pacman: Option<StateFileWatch>,
}

impl Changes {
    async fn next(&mut self) -> io::Result<()> {
        loop {
            tokio::select! {
                changed = Box::pin(self.folder.changed()) => return changed,
                ended = Box::pin(transaction_ended(self.pacman.as_mut())) => match ended {
                    Ok(()) => return Ok(()),
                    Err(error) => self.stop_watching_pacman(&error),
                },
            }
        }
    }

    fn stop_watching_pacman(&mut self, error: &io::Error) {
        if let Some(lock) = self.pacman.take() {
            log::warn!(
                "ext: pacman's lock {} is no longer watched: {error}",
                lock.path().display()
            );
        }
    }

    async fn quiet(&mut self) -> io::Result<()> {
        while let Ok(changed) = time::timeout(QUIET, self.next()).await {
            changed?;
        }
        Ok(())
    }
}

pub(super) struct Installs {
    pub hub: Hub,
    pub folder: PathBuf,
    pub started_with: Vec<Manifest>,
    pub removals: mpsc::Sender<Removed>,
}

impl Installs {
    pub(super) async fn watch(self) {
        let Some(mut changes) = self.changes() else {
            return;
        };
        loop {
            let heard = match changes.next().await {
                Ok(()) => changes.quiet().await,
                Err(error) => Err(error),
            };
            if let Err(error) = heard {
                log::warn!("{} is no longer watched: {error}", self.folder.display());
                return;
            }
            let before_waiting = installed_now(&self.folder).await;
            if restart_reason(&self.started_with, &before_waiting).is_none() {
                continue;
            }
            store_idle(&self.hub).await;
            let now = installed_now(&self.folder).await;
            if let Some(why) = restart_reason(&self.started_with, &now) {
                self.unlink_removed(&now).await;
                restart(&why).await;
                return;
            }
        }
    }

    fn changes(&self) -> Option<Changes> {
        let folder = StateFileWatch::any_entry(self.folder.clone())
            .inspect_err(|error| {
                log::warn!("extensions installed or removed show at the next core start: {error}");
            })
            .ok()?;
        let pacman = StateFileWatch::new(
            installed_package::pacman_database(&util::system_root()),
            PACMAN_LOCK,
        )
        .inspect_err(|error| log::info!("ext: not watching pacman's lock: {error}"))
        .ok();
        Some(Changes { folder, pacman })
    }

    async fn unlink_removed(&self, now: &[Manifest]) {
        let ids = ids_missing_from(&self.started_with, now);
        if ids.is_empty() {
            return;
        }
        let (done, unlinked) = oneshot::channel();
        if self.removals.send(Removed { ids, done }).await.is_ok() {
            drop(unlinked.await);
        }
    }
}

async fn transaction_ended(pacman: Option<&mut StateFileWatch>) -> io::Result<()> {
    let Some(lock) = pacman else {
        return future::pending().await;
    };
    loop {
        lock.changed().await?;
        if !lock.path().exists() {
            return Ok(());
        }
    }
}

async fn installed_now(folder: &Path) -> Vec<Manifest> {
    let reading = folder.to_path_buf();
    task::spawn_blocking(move || manifest::read_installed(&reading))
        .await
        .unwrap_or_default()
}

async fn store_idle(hub: &Hub) {
    let mut follower = hub.follow(&[STORE, STORE_JOB]);
    let busy = || store_busy(hub.get(STORE).as_ref(), hub.get(STORE_JOB).as_ref());
    if !busy() {
        return;
    }
    log::info!("extensions changed: core restarts once the Store's job ends");
    while busy() {
        follower.changed_topics().await;
    }
}

#[must_use]
pub(super) fn store_busy(store: Option<&Value>, job: Option<&Value>) -> bool {
    let backend_ready = store
        .and_then(|store| store.get(BACKEND))
        .and_then(Value::as_str)
        == Some(BACKEND_READY);
    let job_running = job
        .and_then(Value::as_object)
        .is_some_and(|job| !job.is_empty() && job.get(JOB_ENDED).is_none_or(Value::is_null));
    backend_ready && job_running
}

#[must_use]
pub(super) fn restart_reason(started_with: &[Manifest], now: &[Manifest]) -> Option<String> {
    let installed = ids_missing_from(now, started_with);
    let removed = ids_missing_from(started_with, now);
    let changed: Vec<String> = now
        .iter()
        .filter(|manifest| {
            started_with
                .iter()
                .any(|before| before.id == manifest.id && before != *manifest)
        })
        .map(|manifest| manifest.id.clone())
        .collect();
    let said: Vec<String> = [
        ("installed", installed),
        ("removed", removed),
        ("changed", changed),
    ]
    .into_iter()
    .filter(|(_, ids)| !ids.is_empty())
    .map(|(what, ids)| format!("{what}: {}", ids.join(", ")))
    .collect();
    (!said.is_empty()).then(|| format!("extensions {}", said.join("; ")))
}

#[must_use]
pub(super) fn ids_missing_from(these: &[Manifest], those: &[Manifest]) -> Vec<String> {
    these
        .iter()
        .filter(|manifest| !those.iter().any(|other| other.id == manifest.id))
        .map(|manifest| manifest.id.clone())
        .collect()
}

async fn restart(why: &str) {
    log::info!("{why}: core restarts to pick that up");
    let restarted = match UserManager::shared().await {
        Ok(manager) => manager.try_restart(CORE_UNIT).await,
        Err(error) => Err(error),
    };
    if let Err(error) = restarted {
        log::warn!("restarting {CORE_UNIT}: {error}");
    }
}
