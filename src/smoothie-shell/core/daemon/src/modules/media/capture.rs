use std::convert::Infallible;
use std::io;
use std::os::fd::OwnedFd;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use serde_json::json;
use tokio::process::Command;
use tokio::sync::oneshot;

use super::child;
use super::listening::{Beat, Listener, RATE};
use super::watcher::WAVE_TOPIC;
use super::wave::{self, Levels};
use crate::module::Ctx;

const BEAT_EVENT: &str = "media.beat";
const BEAT_CHANNEL: &str = "media.now";
const NODE_PROPERTIES: &str = "{ stream.capture.sink=true node.name=smoothie-music-wallpaper }";
const READ_BYTES: usize = 4096;
const SAMPLE_BYTES: usize = size_of::<f32>();
const THREAD_NAME: &str = "music-wallpaper";

pub(super) struct Listening {
    _recorder: tokio::process::Child,
    publishing: Arc<Mutex<bool>>,
    ended: oneshot::Receiver<Infallible>,
}

fn recorder() -> Command {
    let mut command = child::helper("pw-record");
    command
        .args(["--raw", "--channels", "1", "--format", "f32", "--rate"])
        .arg(RATE.to_string())
        .args(["-P", NODE_PROPERTIES, "-"]);
    command
}

impl Listening {
    pub(super) fn start(ctx: &Ctx) -> io::Result<Listening> {
        Listening::start_with(recorder(), ctx)
    }

    fn start_with(mut command: Command, ctx: &Ctx) -> io::Result<Listening> {
        let mut recorder = command.spawn()?;
        let audio = recorder
            .stdout
            .take()
            .expect("the recorder's stdout is piped")
            .into_owned_fd()?;
        let publishing = Arc::new(Mutex::new(true));
        let (ended_tx, ended) = oneshot::channel();
        let publisher = Publisher {
            ctx: ctx.clone(),
            open: Arc::clone(&publishing),
        };
        thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || {
                let _ends_with_the_thread = ended_tx;
                listen(&audio, &publisher);
            })?;
        Ok(Listening {
            _recorder: recorder,
            publishing,
            ended,
        })
    }

    pub(super) async fn ended(&mut self) {
        let Err(_closed) = (&mut self.ended).await;
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        *self
            .publishing
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = false;
    }
}

struct Publisher {
    ctx: Ctx,
    open: Arc<Mutex<bool>>,
}

impl Publisher {
    fn while_open(&self, publish: impl FnOnce(&Ctx)) {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if *open {
            publish(&self.ctx);
        }
    }

    fn beat(&self, beat: Beat) {
        self.while_open(|ctx| {
            ctx.event(
                BEAT_CHANNEL,
                BEAT_EVENT,
                json!({ "strength": beat.strength }),
            );
        });
    }

    fn levels(&self, levels: Levels) {
        let wave = levels.map(wave::lifted);
        self.while_open(|ctx| ctx.val(WAVE_TOPIC, json!(wave)));
    }
}

struct Samples {
    bytes: [u8; READ_BYTES],
    kept: usize,
    floats: [f32; READ_BYTES / SAMPLE_BYTES],
}

impl Samples {
    fn new() -> Samples {
        Samples {
            bytes: [0; READ_BYTES],
            kept: 0,
            floats: [0.0; READ_BYTES / SAMPLE_BYTES],
        }
    }

    fn read_from(&mut self, audio: &OwnedFd) -> io::Result<Option<&[f32]>> {
        let read = loop {
            match rustix::io::read(audio, &mut self.bytes[self.kept..]) {
                Err(Errno::INTR) => {}
                Err(e) => return Err(e.into()),
                Ok(0) => return Ok(None),
                Ok(read) => break read,
            }
        };
        let filled = self.kept + read;
        let whole = filled / SAMPLE_BYTES;
        let used = whole * SAMPLE_BYTES;
        for (float, raw) in self
            .floats
            .iter_mut()
            .zip(self.bytes[..used].chunks_exact(SAMPLE_BYTES))
        {
            *float = f32::from_le_bytes(raw.try_into().expect("a whole sample"));
        }
        self.bytes.copy_within(used..filled, 0);
        self.kept = filled - used;
        Ok(Some(&self.floats[..whole]))
    }
}

fn audio_ready(audio: &OwnedFd, wait: Option<Duration>) -> io::Result<bool> {
    let timeout = wait
        .map(Timespec::try_from)
        .transpose()
        .map_err(io::Error::other)?;
    let mut fds = [PollFd::new(audio, PollFlags::IN)];
    loop {
        match poll(&mut fds, timeout.as_ref()) {
            Err(Errno::INTR) => {}
            Err(e) => return Err(e.into()),
            Ok(ready) => return Ok(ready > 0),
        }
    }
}

fn listen(audio: &OwnedFd, publisher: &Publisher) {
    if let Err(e) = listen_until_the_end(audio, publisher) {
        log::info!("media: reading the music wallpaper's recording: {e}");
    }
}

fn listen_until_the_end(audio: &OwnedFd, publisher: &Publisher) -> io::Result<()> {
    let started = Instant::now();
    let mut listener = Listener::new();
    let mut samples = Samples::new();
    let mut heard = |beat| publisher.beat(beat);
    loop {
        let wait = listener
            .due()
            .map(|due| due.saturating_sub(started.elapsed()));
        if audio_ready(audio, wait)? {
            let Some(chunk) = samples.read_from(audio)? else {
                return Ok(());
            };
            if listener.push(chunk, started.elapsed(), &mut heard) {
                publisher.levels(listener.levels());
            }
        }
        listener.update(started.elapsed(), &mut heard);
    }
}

#[cfg(test)]
mod tests;
