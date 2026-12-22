use std::time::Duration;

use serde_json::Value;

use super::songs::{self, SECONDS};
use super::{Beat, Listener, RATE};

const GOLDENS: &str = include_str!("../../../../../goldens/media_listening.jsonl");
const SONGS: usize = 6;
const CLOSE: f64 = 1e-6;
const SAME_ENERGY: f64 = 1e-9;

#[derive(Debug, PartialEq)]
struct Sent {
    call: u64,
    step: &'static str,
    on_grid: bool,
    at: f64,
    strength: f64,
}

struct Heard {
    beats: Vec<Sent>,
    levels: Vec<(u64, Vec<f64>)>,
}

fn cases() -> impl Iterator<Item = Value> {
    GOLDENS
        .lines()
        .map(|line| serde_json::from_str(line).expect("a golden line"))
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn whole(value: &Value) -> u64 {
    value.as_u64().expect("a count")
}

fn energy_per_second(audio: &[f32]) -> Vec<f64> {
    audio
        .chunks(RATE as usize)
        .map(|second| {
            second
                .iter()
                .fold(0.0, |e, &s| e + f64::from(s) * f64::from(s))
        })
        .collect()
}

fn listened(audio: &[f32], chunk: usize, levels_every: u64) -> Heard {
    let mut listener = Listener::new();
    let mut heard = Heard {
        beats: Vec::new(),
        levels: Vec::new(),
    };
    for (call, start) in (0..).zip((0..=audio.len() - chunk).step_by(chunk)) {
        let now = Duration::from_secs_f64((start + chunk) as f64 / f64::from(RATE));
        let sent = |step| {
            move |beat: Beat| Sent {
                call,
                step,
                on_grid: beat.on_grid,
                at: beat.at,
                strength: beat.strength,
            }
        };
        let pushed = sent("push");
        listener.push(&audio[start..start + chunk], now, &mut |b| {
            heard.beats.push(pushed(b));
        });
        let updated = sent("update");
        listener.update(now, &mut |b| heard.beats.push(updated(b)));
        if call % levels_every == levels_every - 1 {
            heard.levels.push((call, listener.levels().to_vec()));
        }
    }
    heard
}

fn close(heard: f64, golden: &Value, what: &str) {
    let golden = number(golden);
    assert!(
        (heard - golden).abs() < CLOSE,
        "{what}: heard {heard}, golden {golden}"
    );
}

fn check_song(song: &Value, golden_beats: &[Value], golden_levels: &[Value]) {
    let name = song["name"].as_str().expect("a song name");
    let audio = songs::song(name);
    assert_eq!(audio.len(), SECONDS * RATE as usize);
    let golden_energy = song["energy"].as_array().expect("energy");
    assert_eq!(golden_energy.len(), SECONDS, "{name}: seconds");
    for (second, (heard, golden)) in energy_per_second(&audio)
        .iter()
        .zip(golden_energy)
        .enumerate()
    {
        let golden = number(golden);
        assert!(
            (heard - golden).abs() <= SAME_ENERGY * golden.abs().max(1.0),
            "{name}: the made-up song differs from the mock's in second {second}: {heard} against {golden}"
        );
    }
    let heard = listened(
        &audio,
        usize::try_from(whole(&song["chunk"])).expect("a chunk size"),
        whole(&song["levels_every"]),
    );
    assert_eq!(heard.beats.len(), golden_beats.len(), "{name}: beats sent");
    for (sent, golden) in heard.beats.iter().zip(golden_beats) {
        let what = format!("{name}, call {}", sent.call);
        assert_eq!(sent.call, whole(&golden["call"]), "{what}: when");
        assert_eq!(
            sent.step,
            golden["step"].as_str().expect("a step"),
            "{what}: from"
        );
        assert_eq!(
            sent.on_grid,
            golden["grid"].as_bool().expect("grid or hit"),
            "{what}: kind"
        );
        close(sent.at, &golden["at"], &format!("{what}: at"));
        close(
            sent.strength,
            &golden["strength"],
            &format!("{what}: strength"),
        );
    }
    assert_eq!(heard.levels.len(), golden_levels.len(), "{name}: levels");
    for ((call, levels), golden) in heard.levels.iter().zip(golden_levels) {
        assert_eq!(*call, whole(&golden["call"]));
        let golden_levels = golden["levels"].as_array().expect("levels");
        assert_eq!(
            levels.len(),
            golden_levels.len(),
            "{name}, call {call}: levels"
        );
        for (level, golden) in levels.iter().zip(golden_levels) {
            close(*level, golden, &format!("{name}, call {call}: level"));
        }
    }
}

#[test]
fn sure_beat_hears_what_the_mock_heard() {
    let all: Vec<Value> = cases().collect();
    let of = |case: &str, name: &Value| -> Vec<Value> {
        all.iter()
            .filter(|c| c["case"] == case && c["name"] == *name)
            .cloned()
            .collect()
    };
    let songs: Vec<&Value> = all.iter().filter(|c| c["case"] == "song").collect();
    assert_eq!(songs.len(), SONGS);
    for song in songs {
        check_song(
            song,
            &of("beat", &song["name"]),
            &of("levels", &song["name"]),
        );
    }
}
