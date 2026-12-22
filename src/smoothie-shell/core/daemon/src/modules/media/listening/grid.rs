use std::time::Duration;

use super::{Beat, FPS, Hit, Listener, unit};

const SURE_ENOUGH: f64 = 0.7;
const CALM_SIZE: f64 = 0.85;
const NEAR_BEAT: f64 = 0.25;
const PULL: f64 = 0.2;
const AGREED_ONSET: f64 = 0.5;
const BEAT_GONE_SECS: f64 = 0.08;
const SURE_STEP: f64 = 0.2;
const SIZE_STEP: f64 = 0.3;
const OFF_GRID_ACCENT: f64 = 1.4;
const LEAD_SECS: f64 = 0.08;
const SIZE_FLOOR: f64 = 0.6;
const SIZE_FROM_SURE: f64 = 0.4;

impl Listener {
    pub(super) fn follow_beat(&mut self, at: f64, hit: Option<&Hit>, heard: &mut impl FnMut(Beat)) {
        let beat = self.period / FPS;
        if beat == 0.0 {
            if let Some(hit) = hit {
                heard(hit_beat(at, hit));
            }
            return;
        }
        if let Some(hit) = hit {
            let near = self.pull_towards(hit, beat);
            if self.grid_sure < SURE_ENOUGH || (!near && hit.strength > OFF_GRID_ACCENT) {
                heard(hit_beat(at, hit));
            }
        }
        while self.next_beat != 0.0 && at > self.next_beat + BEAT_GONE_SECS {
            self.beat_went_by(beat);
        }
    }

    fn pull_towards(&mut self, hit: &Hit, beat: f64) -> bool {
        if self.next_beat == 0.0 {
            self.next_beat = hit.t + beat;
        }
        let mut err = hit.t - (self.next_beat - beat);
        if err > beat / 2.0 {
            err -= beat;
        }
        let near = err.abs() < NEAR_BEAT * beat;
        if near {
            self.next_beat += PULL * hit.strength.clamp(0.3, 1.5) * err;
            self.on_grid = self.on_grid.max(hit.strength);
        }
        near
    }

    fn beat_went_by(&mut self, beat: f64) {
        let agreed = self.on_grid > AGREED_ONSET;
        let agreement = if agreed { self.tempo_sure } else { 0.0 };
        self.grid_sure += (agreement - self.grid_sure) * SURE_STEP;
        if agreed {
            self.beat_how += (unit(0.3 + 0.55 * self.on_grid) - self.beat_how) * SIZE_STEP;
        }
        self.on_grid = 0.0;
        self.next_beat += beat;
        self.beat_index += 1;
    }

    fn on_grid_now(&self) -> bool {
        !self.silent && self.grid_sure >= SURE_ENOUGH && self.next_beat != 0.0
    }

    pub(in super::super) fn update(&mut self, now: Duration, heard: &mut impl FnMut(Beat)) {
        let Some(due) = self.due_secs() else {
            return;
        };
        if now.as_secs_f64() >= due {
            self.fired_beat = Some(self.beat_index);
            heard(Beat {
                at: self.next_beat,
                strength: CALM_SIZE
                    * self.beat_how
                    * (SIZE_FLOOR + SIZE_FROM_SURE * self.grid_sure),
                on_grid: true,
            });
        }
    }

    fn due_secs(&self) -> Option<f64> {
        let unsent = self.fired_beat != Some(self.beat_index);
        (self.on_grid_now() && unsent).then(|| self.wall(self.next_beat) - LEAD_SECS)
    }

    pub(in super::super) fn due(&self) -> Option<Duration> {
        self.due_secs()
            .map(|secs| Duration::from_secs_f64(secs.max(0.0)))
    }
}

fn hit_beat(at: f64, hit: &Hit) -> Beat {
    Beat {
        at,
        strength: CALM_SIZE * hit.how,
        on_grid: false,
    }
}
