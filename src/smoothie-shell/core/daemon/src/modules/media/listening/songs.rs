#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the made-up songs are f32 samples, as the mock's are, and a note's index is never negative"
)]

use std::f64::consts::PI;

use super::RATE;

pub(super) const SECONDS: usize = 30;
const LENGTH: usize = SECONDS * RATE as usize;
const NOISE_FLOOR: f64 = 0.004;

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f64 {
        let mut s = self.0;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.0 = s;
        f64::from(s) / 4_294_967_296.0 * 2.0 - 1.0
    }
}

fn kick_at(tau: f64) -> f64 {
    if (0.0..0.5).contains(&tau) {
        (2.0 * PI * (50.0 * tau + 2.0 * (1.0 - (-tau / 0.03).exp()))).sin() * (-tau / 0.15).exp()
    } else {
        0.0
    }
}

fn voiced(mut voice: impl FnMut(f64) -> f64) -> Vec<f32> {
    (0..LENGTH)
        .map(|i| voice(i as f64 / f64::from(RATE)) as f32)
        .collect()
}

fn place_in_beat(t: f64, beat: f64, shift: f64) -> f64 {
    let s = (t - 0.5) / beat + shift;
    ((s % 1.0) + 1.0) % 1.0 * beat
}

struct Pattern<'a> {
    bpm: f64,
    seed: u32,
    kicks: &'a [f64],
    snares: &'a [f64],
    hats: &'a [f64],
    hat_decay: f64,
    silent: &'a [(f64, f64)],
}

fn played(p: &Pattern) -> Vec<f32> {
    let mut noise = Noise(p.seed);
    let beat = 60.0 / p.bpm;
    let bar = 4.0 * beat;
    let since = |place: f64, in_bar: f64| {
        let d = in_bar - place * beat;
        if d < 0.0 { d + bar } else { d }
    };
    let mut out = vec![0.0; LENGTH];
    for (i, sample) in out.iter_mut().enumerate() {
        let at = i as f64 / f64::from(RATE);
        if p.silent.iter().any(|&(from, to)| at >= from && at < to) {
            continue;
        }
        let t = at - 0.5;
        if t < 0.0 {
            continue;
        }
        let in_bar = t % bar;
        let mut v = 0.0;
        for &k in p.kicks {
            v += 0.7 * kick_at(since(k, in_bar));
        }
        for &k in p.snares {
            let tau = since(k, in_bar);
            if (0.0..0.3).contains(&tau) {
                v += 0.35
                    * ((0.6 * noise.next() + 0.4 * (2.0 * PI * 190.0 * tau).sin())
                        * (-tau / 0.07).exp());
            }
        }
        for &k in p.hats {
            let tau = since(k, in_bar);
            if (0.0..0.2).contains(&tau) {
                v += 0.06 * (noise.next() * (-tau / p.hat_decay).exp());
            }
        }
        *sample = (v + NOISE_FLOOR * noise.next()) as f32;
    }
    out
}

fn sub_kick() -> Vec<f32> {
    let mut noise = Noise(3);
    let beat = 60.0 / 140.0;
    voiced(|t| {
        let tau = place_in_beat(t, beat, 0.0);
        let kick = if t > 0.5 {
            (2.0 * PI * 45.0 * tau).sin() * (-tau / 0.25).exp()
        } else {
            0.0
        };
        let note =
            [98.0, 131.0, 110.0, 147.0][((t + 0.37 * beat) / (2.0 * beat)).floor() as usize % 4];
        0.6 * kick
            + 0.45 * (2.0 * PI * note * t).sin() * (0.7 + 0.3 * (t * 2.3).sin())
            + 0.03 * noise.next()
    })
}

fn no_kick() -> Vec<f32> {
    let mut noise = Noise(5);
    let beat = 60.0 / 96.0;
    voiced(|t| {
        let tau = place_in_beat(t, beat, 0.0);
        let clap = if t > 0.5 {
            noise.next() * (-tau / 0.04).exp() * (0.5 + 0.5 * (2.0 * PI * 1800.0 * tau).sin())
        } else {
            0.0
        };
        let pad = (2.0 * PI * 196.0 * t).sin()
            + (2.0 * PI * 247.0 * t).sin()
            + 0.7 * (2.0 * PI * 65.0 * t).sin();
        0.35 * clap + 0.15 * pad
    })
}

fn strums() -> Vec<f32> {
    let mut noise = Noise(7);
    let beat = 60.0 / 100.0;
    voiced(|t| {
        let tau = place_in_beat(t, beat, 0.0);
        let off = place_in_beat(t, beat, 0.5);
        let breakdown = t > 18.0 && t < 24.0;
        let kick = if t > 0.5 && !breakdown {
            (2.0 * PI * (55.0 * tau + 1.8 * (1.0 - (-tau / 0.03).exp()))).sin() * (-tau / 0.2).exp()
        } else {
            0.0
        };
        let mut strum = 0.0;
        for f in [165.0, 220.0, 330.0, 440.0, 660.0, 880.0] {
            strum += (2.0 * PI * f * t).sin();
        }
        strum *= (-off / 0.12).exp() * (1.0 - (-off / 0.008).exp());
        0.6 * kick + 0.12 * strum + 0.02 * noise.next()
    })
}

const EIGHTHS: [f64; 8] = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5];
const SIXTEENTHS: [f64; 16] = [
    0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 2.75, 3.0, 3.25, 3.5, 3.75,
];

pub(super) fn song(name: &str) -> Vec<f32> {
    match name {
        "sub kick 140" => sub_kick(),
        "no kick 96" => no_kick(),
        "strums + breakdown" => strums(),
        "syncopated pop 120" => played(&Pattern {
            bpm: 120.0,
            seed: 11,
            kicks: &[0.0, 1.5, 2.0],
            snares: &[1.0, 3.0],
            hats: &EIGHTHS,
            hat_decay: 0.02,
            silent: &[],
        }),
        "half-time trap 140" => played(&Pattern {
            bpm: 140.0,
            seed: 13,
            kicks: &[0.0, 2.75, 3.5],
            snares: &[2.0],
            hats: &SIXTEENTHS,
            hat_decay: 0.02,
            silent: &[],
        }),
        "four on the floor with silences" => played(&Pattern {
            bpm: 124.0,
            seed: 17,
            kicks: &[0.0, 1.0, 2.0, 3.0],
            snares: &[1.0, 3.0],
            hats: &[0.5, 1.5, 2.5, 3.5],
            hat_decay: 0.05,
            silent: &[(12.0, 12.5), (20.0, 22.5)],
        }),
        other => panic!("no song called {other}"),
    }
}
