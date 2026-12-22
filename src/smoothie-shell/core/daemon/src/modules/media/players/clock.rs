use serde::{Deserialize, Serialize};

const FROZEN_AFTER_SECS: f64 = 1.5;
const SAMPLE_EVERY_SECS: f64 = 2.0;
const RECHECK_LOST_SECS: f64 = 0.5;
const REPORT_MOVED_SECS: f64 = 0.05;
const REPLAY_NEAR_END_SECS: f64 = 2.0;
const DROPPED_TO_SECS: f64 = 0.5;
const DROPPED_FROM_SECS: f64 = 2.0;
const WHOLE_SECOND: f64 = 1.0;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Clock {
    pub(super) key: String,
    pub(super) pos: f64,
    pub(super) at: f64,
    playing: bool,
    rep: Option<f64>,
    rep_at: f64,
    lost: bool,
    pub(super) ask_at: f64,
}

impl Clock {
    pub(super) fn fresh(key: String, reported: Option<f64>, playing: bool, now: f64) -> Clock {
        Clock {
            key,
            pos: reported.unwrap_or(0.0),
            at: now,
            playing,
            rep: reported,
            rep_at: now,
            lost: false,
            ask_at: 0.0,
        }
    }

    pub(super) fn still_good(&self, playing: bool, now: f64) -> bool {
        self.playing == playing && now < self.ask_at
    }

    pub(super) fn estimate(&self, playing: bool, length: f64, now: f64) -> Option<f64> {
        if self.rep.is_none() && length == 0.0 {
            return None;
        }
        let since = if playing { now - self.at } else { 0.0 };
        Some(within_track(self.pos + since, length))
    }

    fn heard(&mut self, reported: Option<f64>, now: f64) {
        self.rep = reported;
        self.rep_at = now;
        self.lost = false;
    }

    fn lost_track_at(&mut self, reported: f64, now: f64) {
        self.rep = Some(reported);
        self.rep_at = now;
        self.lost = true;
    }

    fn moved_to(&self, reported: f64) -> bool {
        self.rep
            .is_none_or(|old| (reported - old).abs() > REPORT_MOVED_SECS)
    }

    pub(super) fn announced(&mut self, position: f64, playing: bool, length: f64, now: f64) {
        self.heard(Some(position), now);
        self.settle_at(within_track(position, length), playing, now);
    }

    fn settle_at(&mut self, position: f64, playing: bool, now: f64) {
        self.pos = position;
        self.at = now;
        self.playing = playing;
        self.ask_at = now + SAMPLE_EVERY_SECS;
    }

    pub(super) fn take_reading(
        &mut self,
        reported: Option<f64>,
        playing: bool,
        length: f64,
        now: f64,
    ) -> Option<f64> {
        let since_last = now - self.at;
        if !self.playing {
            self.rep_at += since_last;
        }
        let mut estimate = self.pos + if self.playing { since_last } else { 0.0 };
        let mut sample_again = SAMPLE_EVERY_SECS;
        let played_again_from_end =
            playing && !self.playing && length != 0.0 && self.pos >= length - REPLAY_NEAR_END_SECS;
        let position = if played_again_from_end {
            self.heard(reported, now);
            0.0
        } else {
            match reported {
                None if length == 0.0 => return None,
                None => estimate,
                Some(r) if self.moved_to(r) && forgets_position(r, estimate, playing) => {
                    self.lost_track_at(r, now);
                    sample_again = RECHECK_LOST_SECS;
                    estimate
                }
                Some(r) if self.moved_to(r) => {
                    self.heard(Some(r), now);
                    self.refined(estimate, r)
                }
                Some(r) => {
                    let frozen = now - self.rep_at > FROZEN_AFTER_SECS;
                    let stalled_then_paused = !playing && r != 0.0;
                    if self.playing && !self.lost && frozen && !stalled_then_paused {
                        self.lost = true;
                        estimate = self.rep.unwrap_or(0.0) + (now - self.rep_at);
                    }
                    if self.lost {
                        estimate
                    } else {
                        self.refined(estimate, r)
                    }
                }
            }
        };
        let position = within_track(position, length);
        self.settle_at(position, playing, now);
        self.ask_at = now + sample_again;
        Some(position)
    }

    fn refined(&self, estimate: f64, reported: f64) -> f64 {
        let may_be_cut_short = reported.fract() == 0.0;
        let latest = reported + WHOLE_SECOND;
        let jumped_back = self.pos > latest;
        if may_be_cut_short && !jumped_back {
            estimate.clamp(reported, latest)
        } else {
            reported
        }
    }
}

fn forgets_position(reported: f64, estimate: f64, playing: bool) -> bool {
    let dropped = reported < DROPPED_TO_SECS && estimate > DROPPED_FROM_SECS;
    let blank_while_playing = playing && reported == 0.0 && estimate > 0.0;
    dropped || blank_while_playing
}

fn within_track(position: f64, length: f64) -> f64 {
    if length == 0.0 {
        position
    } else {
        position.min(length)
    }
}
