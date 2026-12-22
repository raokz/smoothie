use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::{Child, Command};
use tokio::task::{AbortHandle, JoinHandle, JoinSet};
use tokio::time::Instant;

use super::events::EventId;

const PW_PLAY: &str = "pw-play";
const MEDIA_ROLE: &str = "Notification";
pub const SYSTEM_SOUND_PROPERTY: &str = "smoothie.system-sound";
const REPEAT_DROPPED_WITHIN: Duration = Duration::from_millis(150);
const MOST_PLAYING_AT_ONCE: usize = 4;
const RINGS_NO_CLOSER_THAN: Duration = Duration::from_secs(4);
const RING_ENDS_AFTER: Duration = Duration::from_mins(2);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Heard {
    Event(EventId),
    File(PathBuf),
}

struct Ring {
    event: EventId,
    rings: JoinHandle<()>,
}

impl Drop for Ring {
    fn drop(&mut self) {
        self.rings.abort();
    }
}

#[derive(Default)]
pub(super) struct Player {
    pub playing: JoinSet<()>,
    preview: Option<AbortHandle>,
    ring: Option<Ring>,
    last_heard: HashMap<Heard, Instant>,
}

impl Player {
    pub(super) fn play(&mut self, heard: Heard, file: &Path, volume: f64) {
        let now = Instant::now();
        let repeated = self
            .last_heard
            .get(&heard)
            .is_some_and(|at| now.duration_since(*at) < REPEAT_DROPPED_WITHIN);
        self.last_heard
            .retain(|_, at| now.duration_since(*at) < REPEAT_DROPPED_WITHIN);
        self.last_heard.insert(heard, now);
        if repeated || self.playing.len() >= MOST_PLAYING_AT_ONCE {
            return;
        }
        self.started(file, volume);
    }

    pub(super) fn preview(&mut self, file: &Path, volume: f64) {
        if let Some(previous) = self.preview.take() {
            previous.abort();
        }
        self.preview = self.started(file, volume);
    }

    pub(super) fn ring(&mut self, event: EventId, file: &Path, volume: f64) {
        let rings_it = |ring: &Ring| ring.event == event && !ring.rings.is_finished();
        if self.ring.as_ref().is_some_and(rings_it) {
            return;
        }
        let file = file.to_path_buf();
        let rings = tokio::spawn(async move {
            let ended = tokio::time::timeout(RING_ENDS_AFTER, rung_over_and_over(&file, volume));
            if ended.await.is_err() {
                log::info!("a ring nobody stopped ended after {RING_ENDS_AFTER:?}");
            }
        });
        self.ring = Some(Ring { event, rings });
    }

    pub(super) fn ring_stopped(&mut self) {
        self.ring = None;
    }

    fn started(&mut self, file: &Path, volume: f64) -> Option<AbortHandle> {
        let child = child(file, volume)?;
        let file = file.to_path_buf();
        Some(self.playing.spawn(async move {
            played(child, &file).await;
        }))
    }
}

fn child(file: &Path, volume: f64) -> Option<Child> {
    Command::new(PW_PLAY)
        .arg("--media-role")
        .arg(MEDIA_ROLE)
        .arg("--properties")
        .arg(stream_properties())
        .arg("--volume")
        .arg(format!("{:.3}", volume.clamp(0.0, 1.0)))
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .inspect_err(|error| log::warn!("{PW_PLAY} {}: {error}", file.display()))
        .ok()
}

async fn played(mut child: Child, file: &Path) -> bool {
    match child.wait().await {
        Ok(status) if status.success() => true,
        Ok(status) => {
            log::info!("{PW_PLAY} {}: {status}", file.display());
            false
        }
        Err(error) => {
            log::warn!("{PW_PLAY} {}: {error}", file.display());
            false
        }
    }
}

async fn rung_over_and_over(file: &Path, volume: f64) {
    loop {
        let next = Instant::now() + RINGS_NO_CLOSER_THAN;
        let Some(child) = child(file, volume) else {
            return;
        };
        if !played(child, file).await {
            return;
        }
        tokio::time::sleep_until(next).await;
    }
}

fn stream_properties() -> String {
    format!("{{ state.restore-props = false {SYSTEM_SOUND_PROPERTY} = true }}")
}
