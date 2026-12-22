use super::spectrum::{self, BANDS, BASS, CANDIDATES};
use super::tempo::{MAX_LAG, MIN_LAG, centre, correlate};
use super::{FPS, Hit, LEARN_EVERY_FRAMES, Listener, ease, ease_frame, unit};

const FIRST_BEAT_TOP_HZ: f64 = 120.0;
const PEAK_FLOOR_OF_TOP: f64 = 0.002;
const PEAK_HALF_LIFE_SECS: f64 = 4.0;
const WHITENED_GAIN: f64 = 10.0;
const FLUX_MEAN_SECS: f64 = 3.0;
const FLUX_FLOOR: f64 = 0.02;
const ODF_MEAN_SECS: f64 = 4.0;
const LOCAL_FRAMES: usize = 14;
const FIRST_PICK_FRAMES: usize = 16;
const ABOVE_LOCAL: f64 = 1.8;
const ABOVE_MEAN: f64 = 2.4;
const HITS_APART_SECS: f64 = 0.13;
const HIT_AVERAGE_STEP: f64 = 0.15;
const WEIGHTS_SECS: f64 = 2.5;

pub(super) fn first_weights() -> [f64; CANDIDATES + 1] {
    let mut weights = [0.0; CANDIDATES + 1];
    for (band, weight) in weights.iter_mut().enumerate().take(CANDIDATES) {
        if spectrum::centre_hz(band) < FIRST_BEAT_TOP_HZ {
            *weight = 1.0;
        }
    }
    normalise(&mut weights);
    weights
}

fn normalise(values: &mut [f64]) {
    let sum = values.iter().fold(0.0, |s, v| s + v);
    if sum > 0.0 {
        for value in values {
            *value /= sum;
        }
    }
}

impl Listener {
    pub(super) fn whiten_and_flux(&mut self, energy: &[f64; BANDS], flux: &mut [f64; BANDS]) {
        let top = self.peak.iter().fold(0.0, |top: f64, &p| top.max(p));
        let decay = 0.5f64.powf(1.0 / (PEAK_HALF_LIFE_SECS * FPS));
        let mut whitened = [0.0; BANDS];
        for band in 0..BANDS {
            self.peak[band] = energy[band]
                .max(PEAK_FLOOR_OF_TOP * top)
                .max(decay * self.peak[band]);
            whitened[band] = (WHITENED_GAIN * energy[band] / self.peak[band]).ln_1p();
        }
        for band in 0..BANDS {
            let before = if band < BASS {
                self.was[band]
            } else {
                let next = self.was.get(band + 1).copied().unwrap_or(0.0);
                self.was[band - 1].max(self.was[band]).max(next)
            };
            flux[band] = (whitened[band] - before).max(0.0);
            self.flux_mean[band] +=
                (flux[band] - self.flux_mean[band]) * ease_frame(FLUX_MEAN_SECS);
        }
        self.was = whitened;
    }

    fn relative_flux(&self, flux: &[f64; BANDS], band: usize) -> f64 {
        flux[band] / (self.flux_mean[band] + FLUX_FLOOR)
    }

    pub(super) fn onset_strength(&mut self, flux: &[f64; BANDS]) -> f64 {
        let mut odf = 0.0;
        for band in 0..CANDIDATES {
            let relative = self.relative_flux(flux, band);
            self.history[band].push(relative);
            odf += self.weights[band] * relative;
        }
        let mut all = 0.0;
        for band in 0..BANDS {
            all += self.relative_flux(flux, band);
        }
        all /= BANDS as f64;
        self.history[CANDIDATES].push(all);
        odf + self.weights[CANDIDATES] * all
    }

    pub(super) fn pick(&mut self, at: f64) -> Option<Hit> {
        let odf = &self.odf;
        let x = odf.ago(1);
        self.odf_mean += (odf.ago(0) - self.odf_mean) * ease_frame(ODF_MEAN_SECS);
        self.odf_dev +=
            ((odf.ago(0) - self.odf_mean).abs() - self.odf_dev) * ease_frame(ODF_MEAN_SECS);
        if odf.count() < FIRST_PICK_FRAMES {
            return None;
        }
        let local = (0..LOCAL_FRAMES).fold(0.0, |s, k| s + odf.ago(k)) / LOCAL_FRAMES as f64;
        let peak = x >= odf.ago(2) && x >= odf.ago(3) && x > odf.ago(0);
        let over =
            x > (local + ABOVE_LOCAL * self.odf_dev).max(self.odf_mean + ABOVE_MEAN * self.odf_dev);
        let t = at - 1.0 / FPS;
        if !peak || !over || t - self.last_hit < HITS_APART_SECS {
            return None;
        }
        self.last_hit = t;
        self.hit_avg += (x - self.hit_avg) * HIT_AVERAGE_STEP;
        Some(Hit {
            t,
            strength: x / self.hit_avg,
            how: unit(0.3 + 0.7 * x / (1.25 * self.hit_avg)),
        })
    }

    pub(super) fn learn_bands(&mut self) {
        let mut target = [0.0; CANDIDATES + 1];
        for (band, score) in target.iter_mut().enumerate() {
            let regular_and_sharp = self.band_score(band);
            *score = regular_and_sharp * regular_and_sharp;
        }
        normalise(&mut target);
        if !target.iter().any(|&v| v > 0.0) {
            return;
        }
        let k = ease(WEIGHTS_SECS, LEARN_EVERY_FRAMES as f64 / FPS);
        for (weight, target) in self.weights.iter_mut().zip(target) {
            *weight += (target - *weight) * k;
        }
        normalise(&mut self.weights);
    }

    fn band_score(&mut self, band: usize) -> f64 {
        let scratch = &mut self.scratch;
        self.history[band].oldest_first_into(&mut scratch.ordered);
        let x = &scratch.ordered;
        let (mut mean, mut square) = (0.0, 0.0);
        for &v in x {
            mean += v;
            square += v * v;
        }
        mean /= x.len() as f64;
        square /= x.len() as f64;
        let peaky = square / (mean * mean + 1e-9);
        centre(x, &mut scratch.centred);
        let regular = (MIN_LAG..=MAX_LAG).fold(0.0, |best: f64, lag| {
            best.max(correlate(&scratch.centred, lag))
        });
        regular * regular * peaky.sqrt()
    }
}
