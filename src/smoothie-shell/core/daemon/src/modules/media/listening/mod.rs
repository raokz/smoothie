mod grid;
mod levels;
mod onsets;
mod ring;
mod spectrum;
mod tempo;

#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod goldens_tests;
#[cfg(test)]
mod songs;

use std::time::Duration;

use super::wave::{BANDS as LEVELS, Levels};
use ring::Ring;
use spectrum::{BANDS, CANDIDATES, Spectrum};

pub(super) const RATE: u32 = 48_000;
const N: usize = 2048;
const HOP: usize = 512;
const FPS: f64 = RATE as f64 / HOP as f64;
const HISTORY: usize = 563;
const QUIET_RMS: f64 = 1e-4;
const SILENT_AFTER_SECS: f64 = 0.3;
const NEW_SONG_AFTER_SECS: f64 = 1.5;
const LEVELS_HELD_IN_SILENCE: f64 = 0.85;
const LEVELS_CALMED: f64 = 0.9;
const LEARN_EVERY_FRAMES: u64 = 24;
const OFFSET_RISE_PER_FRAME_SECS: f64 = 0.002;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Beat {
    pub(super) at: f64,
    pub(super) strength: f64,
    pub(super) on_grid: bool,
}

struct Hit {
    t: f64,
    strength: f64,
    how: f64,
}

pub(super) struct Listener {
    input: Box<[f32; N]>,
    input_at: usize,
    since: usize,
    samples: u64,
    offset: Option<f64>,
    spectrum: Spectrum,
    levels: Levels,
    peak: [f64; BANDS],
    was: [f64; BANDS],
    flux_mean: [f64; BANDS],
    quick: Levels,
    usual: Levels,
    history: Vec<Ring>,
    weights: [f64; CANDIDATES + 1],
    odf: Ring,
    odf_mean: f64,
    odf_dev: f64,
    hit_avg: f64,
    last_hit: f64,
    frames: u64,
    silent_for: f64,
    silent: bool,
    period: f64,
    period_next: f64,
    period_votes: u32,
    tempo_sure: f64,
    next_beat: f64,
    beat_index: u64,
    phase_next: f64,
    phase_votes: u32,
    fired_beat: Option<u64>,
    on_grid: f64,
    grid_sure: f64,
    beat_how: f64,
    scratch: Scratch,
}

struct Scratch {
    ordered: Vec<f64>,
    centred: Vec<f64>,
    correlations: Vec<f64>,
}

impl Scratch {
    fn new() -> Scratch {
        Scratch {
            ordered: Vec::with_capacity(HISTORY),
            centred: Vec::with_capacity(HISTORY),
            correlations: Vec::with_capacity(tempo::CORRELATIONS),
        }
    }
}

fn ease(tau: f64, dt: f64) -> f64 {
    1.0 - (-dt / tau).exp()
}

fn ease_frame(tau: f64) -> f64 {
    ease(tau, 1.0 / FPS)
}

fn unit(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

impl Listener {
    pub(super) fn new() -> Listener {
        let mut listener = Listener {
            input: Box::new([0.0; N]),
            input_at: 0,
            since: 0,
            samples: 0,
            offset: None,
            spectrum: Spectrum::new(),
            levels: [0.0; LEVELS],
            peak: [0.0; BANDS],
            was: [0.0; BANDS],
            flux_mean: [0.0; BANDS],
            quick: [0.0; LEVELS],
            usual: [0.0; LEVELS],
            history: (0..=CANDIDATES).map(|_| Ring::new(HISTORY)).collect(),
            weights: [0.0; CANDIDATES + 1],
            odf: Ring::new(HISTORY),
            odf_mean: 0.0,
            odf_dev: 0.0,
            hit_avg: 0.0,
            last_hit: 0.0,
            frames: 0,
            silent_for: 0.0,
            silent: true,
            period: 0.0,
            period_next: 0.0,
            period_votes: 0,
            tempo_sure: 0.0,
            next_beat: 0.0,
            beat_index: 0,
            phase_next: 0.0,
            phase_votes: 0,
            fired_beat: None,
            on_grid: 0.0,
            grid_sure: 0.0,
            beat_how: 0.0,
            scratch: Scratch::new(),
        };
        listener.forget();
        listener
    }

    fn forget(&mut self) {
        self.peak = [1e-4; BANDS];
        self.was = [0.0; BANDS];
        self.flux_mean = [0.05; BANDS];
        self.quick = [0.0; LEVELS];
        self.usual = [0.0; LEVELS];
        for history in &mut self.history {
            history.clear();
        }
        self.weights = onsets::first_weights();
        self.odf.clear();
        self.odf_mean = 0.5;
        self.odf_dev = 0.3;
        self.hit_avg = 2.0;
        self.last_hit = -1e9;
        self.frames = 0;
        self.silent_for = 0.0;
        self.period = 0.0;
        self.period_next = 0.0;
        self.period_votes = 0;
        self.tempo_sure = 0.0;
        self.next_beat = 0.0;
        self.beat_index = 0;
        self.phase_next = 0.0;
        self.phase_votes = 0;
        self.fired_beat = None;
        self.on_grid = 0.0;
        self.grid_sure = 0.0;
        self.beat_how = 0.6;
        self.silent = true;
    }

    pub(super) fn levels(&self) -> Levels {
        self.levels
    }

    pub(super) fn push(
        &mut self,
        samples: &[f32],
        heard_at: Duration,
        heard: &mut impl FnMut(Beat),
    ) -> bool {
        let now = heard_at.as_secs_f64();
        let mut framed = false;
        let last = samples.len().saturating_sub(1);
        for (i, &sample) in samples.iter().enumerate() {
            self.input[self.input_at] = sample;
            self.input_at = (self.input_at + 1) % N;
            self.samples += 1;
            self.since += 1;
            if self.since >= HOP {
                self.since = 0;
                let at = self.samples as f64 / f64::from(RATE);
                let off = now - (last - i) as f64 / f64::from(RATE) - at;
                self.offset = Some(match self.offset {
                    None => off,
                    Some(offset) => off.min(offset + OFFSET_RISE_PER_FRAME_SECS),
                });
                self.frame(at, heard);
                framed = true;
            }
        }
        framed
    }

    fn wall(&self, audio_time: f64) -> f64 {
        audio_time + self.offset.unwrap_or(0.0)
    }

    fn frame(&mut self, at: f64, heard: &mut impl FnMut(Beat)) {
        let power = self.spectrum.load(&self.input[..], self.input_at);
        let rms = (power / N as f64).sqrt();
        if rms < QUIET_RMS {
            self.quiet_frame();
            return;
        }
        self.silent_for = 0.0;
        self.silent = false;
        self.frames += 1;
        let mut energy = [0.0; BANDS];
        self.spectrum.energies(&mut energy);
        let mut flux = [0.0; BANDS];
        self.whiten_and_flux(&energy, &mut flux);
        self.song_levels(&energy);
        let odf = self.onset_strength(&flux);
        if self.frames.is_multiple_of(LEARN_EVERY_FRAMES) && self.frames as f64 > FPS {
            self.learn_bands();
        }
        self.odf.push(odf);
        let hit = self.pick(at);
        for level in &mut self.levels {
            *level *= LEVELS_CALMED;
        }
        if self.frames.is_multiple_of(LEARN_EVERY_FRAMES) && self.odf.count() as f64 > 3.0 * FPS {
            self.learn_tempo();
            self.place_beats(at);
        }
        self.follow_beat(at, hit.as_ref(), heard);
    }

    fn quiet_frame(&mut self) {
        self.silent_for += 1.0 / FPS;
        self.silent = self.silent_for > SILENT_AFTER_SECS;
        for level in &mut self.levels {
            *level *= LEVELS_HELD_IN_SILENCE;
        }
        if self.silent_for > NEW_SONG_AFTER_SECS && self.frames > 0 {
            self.forget();
        } else if self.frames > 0 {
            for history in &mut self.history {
                history.push(0.0);
            }
            self.odf.push(0.0);
            self.was = [0.0; BANDS];
        }
    }
}
