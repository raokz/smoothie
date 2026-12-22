use std::fs;
use std::future;
use std::io;
use std::path::Path;
use std::str;

use tokio::io::BufReader;
use tokio::process::{Child, ChildStdout};

use super::capture::Listening;
use super::child;
use crate::module::Ctx;
use crate::util::lines::read_line;

pub(super) const BANDS: usize = 5;
const FULL_SCALE: u64 = 1000;
const QUIET_LIFT: f64 = 0.65;
const CONFIG_FILE_NAME: &str = "smoothie-media-cava.conf";
const CONFIG: &str = "[general]
bars = 5
framerate = 20
[input]
method = pipewire
source = auto
[output]
method = raw
raw_target = /dev/stdout
data_format = ascii
channels = mono
ascii_max_range = 1000
bar_delimiter = 59
frame_delimiter = 10
[smoothing]
noise_reduction = 77
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pace {
    Wave,
    Beat,
}

pub(super) type Levels = [f64; BANDS];

pub(super) const SILENT: Levels = [0.0; BANDS];

fn band_level(digits: &[u8]) -> f64 {
    let raw = str::from_utf8(digits)
        .ok()
        .and_then(|d| d.parse::<u64>().ok())
        .unwrap_or(u64::MAX);
    lifted(raw.min(FULL_SCALE) as f64 / FULL_SCALE as f64)
}

pub(super) fn lifted(level: f64) -> f64 {
    level.powf(QUIET_LIFT)
}

#[must_use]
pub(super) fn levels_of(line: &[u8]) -> Option<Levels> {
    let bands: Vec<f64> = line
        .split(|b| !b.is_ascii_digit())
        .filter(|digits| !digits.is_empty())
        .map(band_level)
        .collect();
    bands.try_into().ok()
}

struct Cava {
    _process: Child,
    output: BufReader<ChildStdout>,
    line: Vec<u8>,
}

impl Cava {
    fn start(runtime: &Path) -> io::Result<Cava> {
        let config = runtime.join(CONFIG_FILE_NAME);
        fs::write(&config, CONFIG)?;
        let mut process = child::helper("cava").arg("-p").arg(&config).spawn()?;
        let output = process.stdout.take().expect("cava's stdout is piped");
        Ok(Cava {
            _process: process,
            output: BufReader::new(output),
            line: Vec::new(),
        })
    }

    async fn next_levels(&mut self) -> Option<Levels> {
        loop {
            match read_line(&mut self.output, &mut self.line).await {
                Ok(true) => {
                    let levels = levels_of(&self.line);
                    self.line.clear();
                    if levels.is_some() {
                        return levels;
                    }
                }
                Ok(false) => return None,
                Err(e) => {
                    log::info!("media: reading cava: {e}");
                    return None;
                }
            }
        }
    }
}

#[derive(Default)]
enum State {
    #[default]
    Off,
    Cava(Box<Cava>),
    Listening(Listening),
    Ended(Pace),
}

impl State {
    fn pace(&self) -> Option<Pace> {
        match self {
            State::Off => None,
            State::Cava(_) => Some(Pace::Wave),
            State::Listening(_) => Some(Pace::Beat),
            State::Ended(pace) => Some(*pace),
        }
    }
}

#[derive(Default)]
pub(super) struct Wave {
    state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    None,
    Silenced,
}

impl Wave {
    pub(super) fn run(&mut self, wanted: Option<Pace>, runtime: &Path, ctx: &Ctx) -> Change {
        let Some(pace) = wanted else {
            let sounding = matches!(self.state, State::Cava(_) | State::Listening(_));
            self.state = State::Off;
            return if sounding {
                Change::Silenced
            } else {
                Change::None
            };
        };
        if self.state.pace() != Some(pace) {
            self.state = State::Off;
            self.state = start(pace, runtime, ctx);
        }
        Change::None
    }

    pub(super) async fn next_levels(&mut self) -> Levels {
        let ended = match &mut self.state {
            State::Cava(cava) => {
                if let Some(levels) = cava.next_levels().await {
                    return levels;
                }
                Pace::Wave
            }
            State::Listening(listening) => {
                listening.ended().await;
                log::info!("media: the music wallpaper stopped listening");
                Pace::Beat
            }
            State::Off | State::Ended(_) => return future::pending().await,
        };
        self.state = State::Ended(ended);
        SILENT
    }
}

fn start(pace: Pace, runtime: &Path, ctx: &Ctx) -> State {
    let started = match pace {
        Pace::Wave => Cava::start(runtime).map(|cava| State::Cava(Box::new(cava))),
        Pace::Beat => Listening::start(ctx).map(State::Listening),
    };
    started.unwrap_or_else(|e| {
        log::info!("media: no wave at {pace:?} pace, it didn't start: {e}");
        State::Ended(pace)
    })
}

#[cfg(test)]
mod goldens {
    use serde_json::Value;

    use super::*;

    const GOLDENS: &str = include_str!("../../../../goldens/media_panel.jsonl");

    #[test]
    fn band_levels_against_their_python() {
        let mut checked = 0;
        for line in GOLDENS.lines() {
            let case: Value = serde_json::from_str(line).unwrap();
            if case["case"] != "wave" {
                continue;
            }
            let levels = levels_of(case["line"].as_str().unwrap().as_bytes()).unwrap_or(SILENT);
            assert_eq!(Value::from(levels.to_vec()), case["levels"], "{case}");
            checked += 1;
        }
        assert_eq!(checked, 10);
    }
}
