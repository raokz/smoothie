use std::sync::Arc;

use super::cuts::Cuts;
use super::presses::Input;
use super::presses::Motion;
use super::presses::Press;

pub(super) type Pcm = Arc<[i16]>;

const RELEASE_GAIN: f64 = 0.6;
const PRESS_GAIN: f64 = 1.0;
const MOST_HELD: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Strike<'cuts> {
    pub pcm: &'cuts Pcm,
    pub gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    pair: u16,
    press_index: usize,
}

#[derive(Debug, Default)]
pub(super) struct Voicing {
    held: Vec<Held>,
}

fn own_cut(cuts: &Cuts<Pcm>, input: Input) -> Option<&Pcm> {
    match input {
        Input::Space => cuts.space.as_ref(),
        Input::Enter => cuts.enter.as_ref(),
        Input::Backspace => cuts.backspace.as_ref(),
        Input::RightButton => cuts.right.as_ref(),
        Input::Key | Input::Button => None,
    }
}

fn release_cut(cuts: &Cuts<Pcm>, press_index: usize) -> Option<&Pcm> {
    cuts.release
        .get(press_index)
        .or_else(|| fastrand::choice(&cuts.release))
}

impl Voicing {
    pub(super) fn strike<'cuts>(
        &mut self,
        cuts: &'cuts Cuts<Pcm>,
        press: Press,
    ) -> Option<Strike<'cuts>> {
        match press.motion {
            Motion::Down => {
                let press_index = fastrand::usize(..cuts.press.len());
                if self.held.len() == MOST_HELD {
                    self.held.remove(0);
                }
                self.held.push(Held {
                    pair: press.pair,
                    press_index,
                });
                Some(Strike {
                    pcm: own_cut(cuts, press.input).unwrap_or(&cuts.press[press_index]),
                    gain: PRESS_GAIN,
                })
            }
            Motion::Up => {
                let held = self.held.iter().position(|held| held.pair == press.pair)?;
                let held = self.held.remove(held);
                Some(Strike {
                    pcm: release_cut(cuts, held.press_index)?,
                    gain: RELEASE_GAIN,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::ops::Range;

    use super::*;

    fn cut(level: i16) -> Pcm {
        vec![level; 4].into()
    }

    fn pool(levels: Range<i16>) -> Vec<Pcm> {
        levels.map(cut).collect()
    }

    fn board() -> Cuts<Pcm> {
        Cuts {
            press: pool(0..8),
            release: pool(100..104),
            space: Some(cut(57)),
            enter: Some(cut(28)),
            backspace: None,
            right: Some(cut(273)),
        }
    }

    fn down(input: Input, pair: u16) -> Press {
        Press {
            input,
            motion: Motion::Down,
            pair,
        }
    }

    fn up(input: Input, pair: u16) -> Press {
        Press {
            input,
            motion: Motion::Up,
            pair,
        }
    }

    fn level(strike: Option<Strike<'_>>) -> Option<i16> {
        strike.map(|strike| strike.pcm[0])
    }

    #[test]
    fn keys_and_buttons_play_the_whole_pool() {
        let cuts = board();
        for input in [Input::Key, Input::Button] {
            let mut voicing = Voicing::default();
            let voices: BTreeSet<Option<i16>> = (0..500)
                .map(|pair| level(voicing.strike(&cuts, down(input, pair))))
                .collect();
            assert_eq!(voices.len(), 8, "{voices:?}");
        }
    }

    #[test]
    fn named_keys_and_the_right_button_use_their_own_cut_when_there_is_one() {
        let cuts = board();
        let mut voicing = Voicing::default();
        let mut pressed = |input| level(voicing.strike(&cuts, down(input, 1))).unwrap();
        assert_eq!(pressed(Input::Space), 57);
        assert_eq!(pressed(Input::Enter), 28);
        assert_eq!(pressed(Input::RightButton), 273);
        let backspace = pressed(Input::Backspace);
        assert!((0..8).contains(&backspace), "no own cut: from the pool");
    }

    #[test]
    fn a_release_matches_its_press_and_is_quieter() {
        let cuts = board();
        let mut voicing = Voicing::default();
        for pair in (0..100).step_by(2) {
            let first = level(voicing.strike(&cuts, down(Input::Key, pair))).unwrap();
            voicing.strike(&cuts, down(Input::Key, pair + 1));
            let released = voicing.strike(&cuts, up(Input::Key, pair)).unwrap();
            let released_level = released.pcm[0];
            if first < 4 {
                assert_eq!(released_level, 100 + first, "the same index");
            } else {
                assert!((100..104).contains(&released_level), "a shorter pool");
            }
            assert!(released.gain < PRESS_GAIN);
            voicing.strike(&cuts, up(Input::Key, pair + 1));
        }
    }

    #[test]
    fn no_release_cuts_or_no_press_means_a_silent_release() {
        let mut cuts = board();
        let mut voicing = Voicing::default();
        assert_eq!(voicing.strike(&cuts, up(Input::Key, 1)), None);
        cuts.release.clear();
        voicing.strike(&cuts, down(Input::Button, 2));
        assert_eq!(voicing.strike(&cuts, up(Input::Button, 2)), None);
    }

    #[test]
    fn releases_that_never_come_are_forgotten() {
        let cuts = board();
        let mut voicing = Voicing::default();
        for pair in 0..500 {
            voicing.strike(&cuts, down(Input::Key, pair));
        }
        assert_eq!(voicing.held.len(), MOST_HELD);
        assert!(voicing.strike(&cuts, up(Input::Key, 499)).is_some());
        assert!(voicing.strike(&cuts, up(Input::Key, 0)).is_none());
    }
}
