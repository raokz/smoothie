use super::spectrum::{BANDS, level_group};
use super::{FPS, LEVELS, Listener, ease_frame, unit};

const QUICK_SECS: f64 = 0.03;
const USUAL_FIRST_SECS: f64 = 0.2;
const USUAL_SECS: f64 = 6.0;
const USUAL_FLOOR: f64 = 0.35;
const USUAL_RANGE: f64 = 1.65;

impl Listener {
    pub(super) fn song_levels(&mut self, energy: &[f64; BANDS]) {
        let mut sum = [0.0; LEVELS];
        for (band, &e) in energy.iter().enumerate() {
            sum[level_group(band)] += e * e;
        }
        let usual_secs = USUAL_SECS.min(USUAL_FIRST_SECS + self.frames as f64 / FPS);
        for (group, summed) in sum.iter().enumerate() {
            let amplitude = summed.sqrt();
            self.quick[group] += (amplitude - self.quick[group]) * ease_frame(QUICK_SECS);
            self.usual[group] += (amplitude - self.usual[group]) * ease_frame(usual_secs);
            self.levels[group] =
                unit((self.quick[group] / (self.usual[group] + 1e-9) - USUAL_FLOOR) / USUAL_RANGE);
        }
    }
}
