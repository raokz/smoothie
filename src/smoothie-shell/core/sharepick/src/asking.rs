use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use serde_json::json;
use smoothie_core_proto::client::Client;
use smoothie_core_proto::{Role, paths};

use crate::offer::Offer;
use crate::selection;

const CORE_ANSWERS_WITHIN: Duration = Duration::from_secs(1);
const CORE_PINGED_WITHIN: Duration = Duration::from_secs(5);
const CORE_CHECKED_EVERY: Duration = Duration::from_secs(20);
const CHECKS_MISSED_TO_GIVE_UP: u32 = 2;
const PICK: &str = "share.pick";
const PING: &str = "core.ping";
const CANCELED: &str = "canceled";
const BUSY: &str = "busy";

pub(crate) enum Picked {
    Chosen(String),
    Dismissed,
    Unavailable,
}

pub(crate) fn picked(offer: &Offer) -> Picked {
    let Some(mut client) = connect(CORE_ANSWERS_WITHIN) else {
        return Picked::Unavailable;
    };
    let (sender, receiver) = mpsc::channel();
    let args = offer.to_args();
    thread::spawn(move || {
        sender.send(client.call(PICK, args)).ok();
    });
    let mut missed = 0;
    let called = loop {
        match receiver.recv_timeout(CORE_CHECKED_EVERY) {
            Ok(called) => break called,
            Err(RecvTimeoutError::Timeout) if core_answers() => missed = 0,
            Err(RecvTimeoutError::Timeout) if missed + 1 < CHECKS_MISSED_TO_GIVE_UP => missed += 1,
            Err(_) => return Picked::Dismissed,
        }
    };
    match called {
        Ok(Ok(answer)) => selection::line(&answer).map_or(Picked::Unavailable, Picked::Chosen),
        Ok(Err(refusal)) if [CANCELED, BUSY].contains(&refusal.code.as_str()) => Picked::Dismissed,
        Ok(Err(_)) | Err(_) => Picked::Unavailable,
    }
}

fn core_answers() -> bool {
    let Some(mut client) = connect(CORE_PINGED_WITHIN) else {
        return false;
    };
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        sender
            .send(matches!(client.call(PING, json!({})), Ok(Ok(_))))
            .ok();
    });
    receiver.recv_timeout(CORE_PINGED_WITHIN).unwrap_or(false)
}

fn connect(within: Duration) -> Option<Client> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        if let Ok(client) = Client::connect(&paths::live_dir().join(paths::SOCKET), Role::Ctl) {
            sender.send(client).ok();
        }
    });
    receiver.recv_timeout(within).ok()
}
