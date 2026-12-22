use super::{FPS, Listener, unit};

pub(super) const MIN_LAG: usize = 28;
pub(super) const MAX_LAG: usize = 94;
pub(super) const CORRELATIONS: usize = 2 * MAX_LAG + 2;
const LIKELY_BPM: f64 = 120.0;
const LIKELY_SPREAD_OCTAVES: f64 = 0.8;
const BAR_SHARE: f64 = 0.5;
const SURE_STEP: f64 = 0.3;
const SAME_TEMPO: f64 = 0.05;
const TEMPO_STEP: f64 = 0.2;
const VOTES_TO_CHANGE: u32 = 3;
const VOTES_TO_CHANGE_OCTAVE: u32 = 8;
const OCTAVE_SLACK: f64 = 0.06;
const COMB_FADE: f64 = 0.9;
const BEAT_BEHIND_SECS: f64 = 0.05;
const SAME_PHASE: f64 = 0.12;
const PHASE_STEP: f64 = 0.3;
const NEW_PHASE: f64 = 0.1;
const VOTES_TO_MOVE_PHASE: u32 = 3;

pub(super) fn centre(x: &[f64], out: &mut Vec<f64>) {
    let mean = x.iter().fold(0.0, |s, v| s + v) / x.len().max(1) as f64;
    out.clear();
    out.extend(x.iter().map(|v| v - mean));
}

pub(super) fn correlate(x: &[f64], lag: usize) -> f64 {
    let mut shared = 0.0;
    for i in lag..x.len() {
        shared += x[i] * x[i - lag];
    }
    let energy = x.iter().fold(0.0, |e, v| e + v * v);
    if energy > 0.0 {
        shared / energy * x.len() as f64 / (x.len() - lag) as f64
    } else {
        0.0
    }
}

fn same_beat_counted_differently(ratio: f64) -> bool {
    (ratio / 2.0 - 1.0).abs() < OCTAVE_SLACK || (ratio * 2.0 - 1.0).abs() < OCTAVE_SLACK
}

fn bend(left: f64, middle: f64, right: f64) -> f64 {
    let curve = left - 2.0 * middle + right;
    if curve < 0.0 {
        (0.5 * (left - right) / curve).clamp(-0.5, 0.5)
    } else {
        0.0
    }
}

fn wrapped(diff: f64, beat: f64) -> f64 {
    let mut diff = diff % beat;
    if diff > beat / 2.0 {
        diff -= beat;
    }
    if diff < -beat / 2.0 {
        diff += beat;
    }
    diff
}

impl Listener {
    pub(super) fn learn_tempo(&mut self) {
        let scratch = &mut self.scratch;
        self.odf.oldest_first_into(&mut scratch.ordered);
        centre(&scratch.ordered, &mut scratch.centred);
        let c = &scratch.centred;
        let ac = &mut scratch.correlations;
        ac.clear();
        ac.resize(CORRELATIONS, 0.0);
        let mut lag = MIN_LAG;
        while lag < CORRELATIONS && (lag as f64) < c.len() as f64 / 2.0 {
            ac[lag] = correlate(c, lag);
            lag += 1;
        }
        let (mut best, mut lag) = (0.0, 0);
        for candidate in MIN_LAG..=MAX_LAG {
            let bpm = 60.0 * FPS / candidate as f64;
            let octaves = (bpm / LIKELY_BPM).log2() / LIKELY_SPREAD_OCTAVES;
            let prior = (-0.5 * (octaves * octaves)).exp();
            let score = prior * (ac[candidate] + BAR_SHARE * ac[2 * candidate]);
            if score > best {
                best = score;
                lag = candidate;
            }
        }
        if lag == 0 {
            return;
        }
        let exact = lag as f64 + bend(ac[lag - 1], ac[lag], ac[lag + 1]);
        self.tempo_sure += (unit(ac[lag] * 2.0) - self.tempo_sure) * SURE_STEP;
        self.settle_period(exact);
    }

    fn settle_period(&mut self, exact: f64) {
        if self.period == 0.0 {
            self.period = exact;
            return;
        }
        let near_next = (exact / self.period_next - 1.0).abs() < SAME_TEMPO;
        if (exact / self.period - 1.0).abs() < SAME_TEMPO {
            self.period += (exact - self.period) * TEMPO_STEP;
            self.period_votes = 0;
        } else if near_next {
            self.period_votes += 1;
            let needed = if same_beat_counted_differently(exact / self.period) {
                VOTES_TO_CHANGE_OCTAVE
            } else {
                VOTES_TO_CHANGE
            };
            if self.period_votes >= needed {
                self.period = exact;
                self.period_votes = 0;
            }
        } else {
            self.period_next = exact;
            self.period_votes = 1;
        }
    }

    pub(super) fn place_beats(&mut self, at: f64) {
        let period = self.period;
        if period == 0.0 {
            return;
        }
        let back = self.comb_back(period);
        let beat = period / FPS;
        let mut next = at - back / FPS;
        while next < at - BEAT_BEHIND_SECS {
            next += beat;
        }
        if self.next_beat == 0.0 {
            self.next_beat = next;
            return;
        }
        let diff = wrapped(next - self.next_beat, beat);
        if diff.abs() < SAME_PHASE * beat {
            self.next_beat += PHASE_STEP * diff;
            self.phase_votes = 0;
            return;
        }
        if wrapped(next - self.phase_next, beat).abs() < NEW_PHASE * beat {
            self.phase_votes += 1;
            if self.phase_votes >= VOTES_TO_MOVE_PHASE {
                self.next_beat += diff;
                self.phase_votes = 0;
            }
        } else {
            self.phase_votes = 1;
        }
        self.phase_next = next;
    }

    fn comb_back(&mut self, period: f64) -> f64 {
        let x = &mut self.scratch.ordered;
        self.odf.oldest_first_into(x);
        let newest = x.len() as f64 - 1.0;
        let (mut best, mut back) = (-1.0, 0.0);
        let mut phase = 0.0;
        while phase < period {
            let (mut sum, mut weight) = (0.0, 1.0);
            let mut position = newest - phase;
            while position >= 1.0 {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "the comb's position is at least 1 and inside the history"
                )]
                let i = position.round() as usize;
                let after = x.get(i + 1).copied().unwrap_or(0.0);
                sum += weight * x[i - 1].max(x[i]).max(after);
                position -= period;
                weight *= COMB_FADE;
            }
            if sum > best {
                best = sum;
                back = phase;
            }
            phase += 1.0;
        }
        back
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FPS, HISTORY};
    use super::*;

    const FASTEST_BPM: f64 = 200.0;
    const SLOWEST_BPM: f64 = 60.0;
    const HISTORY_SECS: f64 = 6.0;

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "frame counts are small and positive"
    )]
    fn lags_and_history_are_the_tempos_and_seconds_they_name() {
        let frames = |secs: f64| (secs * FPS).round() as usize;
        assert_eq!(MIN_LAG, frames(60.0 / FASTEST_BPM));
        assert_eq!(MAX_LAG, frames(60.0 / SLOWEST_BPM));
        assert_eq!(HISTORY, frames(HISTORY_SECS));
    }
}
