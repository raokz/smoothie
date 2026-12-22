use std::io;
use std::os::fd::OwnedFd;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use rustix::event::PollFd;
use rustix::event::PollFlags;
use rustix::event::Timespec;

use super::cuts::Cuts;
use super::mixer::Mixer;
use super::mixer::Tone;
use super::presses::Press;
use super::presses::Presses;
use super::sample::CHANNELS;
use super::sound_card::Output;
use super::sound_card::OutputError;
use super::sound_card::SoundCard;
use super::speaker::Speaker;
use super::voicing::Pcm;
use super::voicing::Voicing;
const EVENTFD_COUNTER_BYTES: usize = 8;

#[derive(Debug, Clone)]
pub(super) struct Sounds {
    pub key: Option<Cuts<Pcm>>,
    pub click: Option<Cuts<Pcm>>,
    pub volume: f64,
}

impl Sounds {
    fn sounded(&self, voicing: &mut Voicing, mixer: &mut Mixer, presses: &[Press]) -> bool {
        let mut sounded = false;
        for press in presses {
            let cuts = if press.input.is_button() {
                self.click.as_ref()
            } else {
                self.key.as_ref()
            };
            let Some(strike) = cuts.and_then(|cuts| voicing.strike(cuts, *press)) else {
                continue;
            };
            mixer.press(strike.pcm, Tone::varied(self.volume * strike.gain));
            sounded = true;
        }
        sounded
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Running,
    Stopped,
}

enum Rang {
    Out,
    Stopped,
    Failed(OutputError),
    Deaf(io::Error),
}

pub(super) struct Controls {
    pub latest: Receiver<Sounds>,
    pub wake: OwnedFd,
}

impl Controls {
    fn wait_for(&self, presses: &Presses, timeout: Option<Duration>) {
        let input = presses.as_fd();
        let mut ready = [
            PollFd::new(&input, PollFlags::IN),
            PollFd::new(&self.wake, PollFlags::IN),
        ];
        let timeout = timeout.and_then(|timeout| Timespec::try_from(timeout).ok());
        if rustix::event::poll(&mut ready, timeout.as_ref()).is_ok() {
            self.clear_wake_if_set();
        }
    }

    fn clear_wake_if_set(&self) {
        let mut counter = [0_u8; EVENTFD_COUNTER_BYTES];
        rustix::io::read(&self.wake, &mut counter).ok();
    }

    fn take_latest(&self, sounds: &mut Sounds) -> Flow {
        loop {
            match self.latest.try_recv() {
                Ok(latest) => *sounds = latest,
                Err(TryRecvError::Empty) => return Flow::Running,
                Err(TryRecvError::Disconnected) => return Flow::Stopped,
            }
        }
    }
}

pub(super) fn sound_presses(controls: &Controls, mut sounds: Sounds) {
    let card = match SoundCard::load() {
        Ok(card) => card,
        Err(error) => return log::warn!("clicks: {error}; no key or click sounds"),
    };
    let mut presses = match Presses::from_hyprland() {
        Ok(presses) => presses,
        Err(error) => return log::warn!("clicks: {error}; no key or click sounds"),
    };
    let mut speaker = Speaker::new(&card);
    let mut voicing = Voicing::default();
    loop {
        controls.wait_for(&presses, speaker.closes_in());
        if controls.take_latest(&mut sounds) == Flow::Stopped {
            return;
        }
        let heard = match presses.read() {
            Ok(heard) => heard,
            Err(error) => return log::warn!("clicks: {error}; no more key or click sounds"),
        };
        let mut mixer = Mixer::new();
        if !sounds.sounded(&mut voicing, &mut mixer, &heard) {
            speaker.close_if_rested();
            continue;
        }
        let Some(output) = speaker.ready() else {
            continue;
        };
        let ringing = Ringing {
            sounds: &mut sounds,
            voicing: &mut voicing,
            mixer,
        };
        match ringing.rung(output, &mut presses, controls) {
            Rang::Out => speaker.rest(),
            Rang::Stopped => return,
            Rang::Failed(error) => speaker.close_after(&error),
            Rang::Deaf(error) => return log::warn!("clicks: {error}; no more key or click sounds"),
        }
    }
}

struct Ringing<'thread> {
    sounds: &'thread mut Sounds,
    voicing: &'thread mut Voicing,
    mixer: Mixer,
}

impl Ringing<'_> {
    fn rung(mut self, output: &Output<'_>, presses: &mut Presses, controls: &Controls) -> Rang {
        let mut period = vec![0_i16; output.period_frames() * CHANNELS];
        loop {
            if controls.take_latest(self.sounds) == Flow::Stopped {
                return Rang::Stopped;
            }
            let heard = match presses.read() {
                Ok(heard) => heard,
                Err(error) => return Rang::Deaf(error),
            };
            self.sounds.sounded(self.voicing, &mut self.mixer, &heard);
            if self.mixer.may_rest() {
                return Rang::Out;
            }
            self.mixer.fill(&mut period);
            if let Err(error) = output.write(&period) {
                return Rang::Failed(error);
            }
        }
    }
}
