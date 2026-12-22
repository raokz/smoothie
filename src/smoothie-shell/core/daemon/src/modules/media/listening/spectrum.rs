use std::f64::consts::PI;

use super::{N, RATE};

const EDGES: [usize; BANDS + 1] = [
    1, 2, 3, 4, 5, 6, 7, 9, 11, 14, 17, 20, 24, 29, 34, 40, 48, 57, 68, 81, 96, 114, 136, 162, 193,
    230, 274, 326, 388, 461, 548, 652, 683,
];
pub(super) const BANDS: usize = 32;
pub(super) const BASS: usize = 9;
pub(super) const CANDIDATES: usize = 15;
const BIN_HZ: f64 = RATE as f64 / N as f64;
const LEVEL_GROUP_TOPS_HZ: [f64; 4] = [150.0, 500.0, 2000.0, 6000.0];

pub(super) fn centre_hz(band: usize) -> f64 {
    (EDGES[band] + EDGES[band + 1] - 1) as f64 / 2.0 * BIN_HZ
}

pub(super) fn level_group(band: usize) -> usize {
    let centre = centre_hz(band);
    LEVEL_GROUP_TOPS_HZ
        .iter()
        .position(|&top| centre < top)
        .unwrap_or(LEVEL_GROUP_TOPS_HZ.len())
}

pub(super) struct Spectrum {
    window: Vec<f32>,
    reversed: Vec<usize>,
    cos: Vec<f64>,
    sin: Vec<f64>,
    re: Vec<f64>,
    im: Vec<f64>,
}

impl Spectrum {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the window is f32, as the mock's"
    )]
    pub(super) fn new() -> Spectrum {
        let turn = |i: usize| 2.0 * PI * i as f64 / N as f64;
        let bits = N.trailing_zeros();
        Spectrum {
            window: (0..N).map(|i| (0.5 - 0.5 * turn(i).cos()) as f32).collect(),
            reversed: (0..N)
                .map(|i| i.reverse_bits() >> (usize::BITS - bits))
                .collect(),
            cos: (0..N / 2).map(|i| turn(i).cos()).collect(),
            sin: (0..N / 2).map(|i| -turn(i).sin()).collect(),
            re: vec![0.0; N],
            im: vec![0.0; N],
        }
    }

    pub(super) fn load(&mut self, input: &[f32], start: usize) -> f64 {
        let mut power = 0.0;
        for i in 0..N {
            let sample = f64::from(input[(start + i) % N]);
            self.re[i] = sample * f64::from(self.window[i]);
            self.im[i] = 0.0;
            power += sample * sample;
        }
        power
    }

    pub(super) fn energies(&mut self, energy: &mut [f64; BANDS]) {
        self.transform();
        for (band, out) in energy.iter_mut().enumerate() {
            let bins = EDGES[band]..EDGES[band + 1];
            let width = bins.len() as f64;
            let sum: f64 = bins
                .map(|k| self.re[k].hypot(self.im[k]))
                .fold(0.0, |s, m| s + m);
            *out = sum / width;
        }
    }

    fn transform(&mut self) {
        let (re, im) = (&mut self.re, &mut self.im);
        for i in 0..N {
            let j = self.reversed[i];
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut size = 2;
        while size <= N {
            let half = size / 2;
            let step = N / size;
            for s in (0..N).step_by(size) {
                for k in 0..half {
                    let (c, si) = (self.cos[k * step], self.sin[k * step]);
                    let (a, b) = (s + k, s + k + half);
                    let tr = re[b] * c - im[b] * si;
                    let ti = re[b] * si + im[b] * c;
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            size *= 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASS_TOP_HZ: f64 = 300.0;
    const CANDIDATES_TOP_HZ: f64 = 1000.0;

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "band edges are small positive bin numbers"
    )]
    fn bands_are_single_bins_in_the_bass_then_quarter_octaves() {
        let mut edges = vec![1, 2, 3, 4, 5, 6, 7, 9, 11, 14];
        let mut edge: usize = 14;
        while edge < 683 {
            edge = (edge + 1).max((edge as f64 * 2f64.powf(0.25)).round() as usize);
            edges.push(edge.min(683));
        }
        assert_eq!(edges, EDGES);
    }

    #[test]
    fn bass_and_candidates_end_where_their_names_say() {
        let below = |hz: f64| (0..BANDS).filter(|&b| centre_hz(b) < hz).count();
        assert_eq!(below(BASS_TOP_HZ), BASS);
        assert_eq!(below(CANDIDATES_TOP_HZ), CANDIDATES);
    }
}
