use serde_json::Value;
use smoothie_link_proto::PublicKey;
use tokio::sync::mpsc;
use tokio::sync::oneshot;

use super::hands_free::Failure;
use super::hands_free::Taken;
use super::over::End;
use crate::packet::CALL;
use crate::packet::CALL_ACTIVE;
use crate::packet::CALL_ENDED;
use crate::packet::CALL_PRESSED;

pub(super) type Events = mpsc::UnboundedSender<Event>;

pub(super) type Reply = oneshot::Sender<Result<(), String>>;

pub(super) enum Wish {
    Answer(Reply),
    HangUp,
    Mute(bool),
}

pub(super) enum Told {
    Call,
    Ended,
    Active,
    Pressed,
}

impl Told {
    pub(super) fn of(kind: &str) -> Option<Self> {
        Some(match kind {
            CALL => Self::Call,
            CALL_ENDED => Self::Ended,
            CALL_ACTIVE => Self::Active,
            CALL_PRESSED => Self::Pressed,
            _ => return None,
        })
    }
}

pub(super) enum Event {
    Told {
        peer: PublicKey,
        told: Told,
        body: Value,
    },
    Wish(Wish),
    Taken {
        id: u64,
        result: Result<Taken, Failure>,
    },
    EndDone {
        id: u64,
        result: Result<(), Failure>,
    },
    ErrandLost(u64),
    Muted {
        generation: u64,
        on: bool,
        result: Result<(), String>,
    },
    HereEnded(u64, End),
    ErrandChecked {
        id: u64,
        over: bool,
    },
    DevicesChanged,
    Forgotten(String),
    Stop(oneshot::Sender<()>),
}
