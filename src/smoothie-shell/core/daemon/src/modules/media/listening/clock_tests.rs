use std::time::Duration;

use super::songs;
use super::{Beat, Listener, RATE};

const CHUNK: usize = 1024;
const HEARD_AFTER_SECS: f64 = 0.03;
const STALL_AROUND_SECS: f64 = 15.0;
const STALL_HALF_SECS: f64 = 0.15;
const LEAD_SECS: f64 = 0.08;
const ON_TIME_SECS: f64 = 0.005;
const NUDGE_SECS: f64 = 1e-4;
const SAME_BEAT_SECS: f64 = 1e-9;
const CLOCK_ROUNDING_SECS: f64 = 1e-6;

struct Sent {
    beat: Beat,
    at: f64,
}

impl Sent {
    fn late(&self) -> f64 {
        self.at - (self.beat.at + HEARD_AFTER_SECS - LEAD_SECS)
    }
}

fn heard_at(chunk: usize, stall: Option<(f64, f64)>) -> f64 {
    let heard = ((chunk + 1) * CHUNK) as f64 / f64::from(RATE) + HEARD_AFTER_SECS;
    match stall {
        Some((from, to)) if heard >= from && heard < to => to,
        _ => heard,
    }
}

fn listened(audio: &[f32], stall: Option<(f64, f64)>) -> Vec<Sent> {
    let mut listener = Listener::new();
    let mut sent = Vec::new();
    let chunks: Vec<&[f32]> = audio.chunks_exact(CHUNK).collect();
    let mut next = 0;
    let mut now = 0.0;
    while next < chunks.len() {
        let clock = Duration::from_secs_f64(now);
        let mut beats = Vec::new();
        while next < chunks.len() && heard_at(next, stall) <= now {
            listener.push(chunks[next], clock, &mut |beat| beats.push(beat));
            next += 1;
        }
        listener.update(clock, &mut |beat| beats.push(beat));
        sent.extend(
            beats
                .into_iter()
                .filter(|beat| beat.on_grid)
                .map(|beat| Sent { beat, at: now }),
        );
        let audio_at = heard_at(next, stall);
        now = match listener.due().map(|due| due.as_secs_f64()) {
            Some(due) if due < audio_at => due.max(now + NUDGE_SECS),
            _ => audio_at,
        };
    }
    sent
}

#[test]
fn grid_beats_go_out_on_time_through_a_stall_in_the_audio() {
    let audio = songs::song("sub kick 140");
    let steady = listened(&audio, None);
    let in_stall = steady
        .iter()
        .map(|sent| sent.beat.at + HEARD_AFTER_SECS - LEAD_SECS)
        .find(|&due| due > STALL_AROUND_SECS)
        .expect("a grid beat after the stall's place");
    let stall = (in_stall - STALL_HALF_SECS, in_stall + STALL_HALF_SECS);
    let stalled = listened(&audio, Some(stall));
    assert!(
        stalled
            .iter()
            .any(|sent| sent.at > stall.0 && sent.at < stall.1),
        "a grid beat falls inside the stall"
    );
    assert_eq!(stalled.len(), steady.len(), "every grid beat went out");
    for (stalled, steady) in stalled.iter().zip(&steady) {
        assert!(
            (stalled.beat.at - steady.beat.at).abs() < SAME_BEAT_SECS,
            "the same beats"
        );
        for sent in [stalled, steady] {
            let late = sent.late();
            assert!(
                (-CLOCK_ROUNDING_SECS..ON_TIME_SECS).contains(&late),
                "the grid beat at {:.3} went out {late:.4} s after it was due",
                sent.beat.at
            );
        }
    }
}
