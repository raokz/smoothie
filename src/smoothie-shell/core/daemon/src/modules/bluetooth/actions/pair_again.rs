use std::time::Duration;

use serde_json::json;
use tokio::time::Instant;

use super::super::Watcher;
use super::super::view::Read;
use super::{Act, Busy, remove_device};
use crate::mailbox::{CmdError, Reply};
use crate::util::bus_call::CallError;

const LOOK_FOR: Duration = Duration::from_mins(2);

#[derive(PartialEq, Eq)]
enum Step {
    Removing,
    Looking,
}

pub(super) struct PairingAgain {
    pub(super) device: String,
    name: String,
    step: Step,
    pub(super) until: Instant,
}

impl PairingAgain {
    pub(super) fn note(&self) -> Option<String> {
        (self.step == Step::Looking)
            .then(|| format!("Put “{}” in pairing mode to pair it again.", self.name))
    }

    pub(super) fn not_found(&self) -> String {
        format!(
            "Couldn't find “{}” again. If it's in the list, tap it to pair.",
            self.name
        )
    }

    fn is_back(&self, s: &Read) -> bool {
        self.step == Step::Looking && s.devices.iter().any(|d| d.path == self.device && !d.paired)
    }
}

impl Watcher {
    pub(super) fn pair_again(&mut self, device: String, reply: Reply, s: &Read) {
        let Some(d) = s.devices.iter().find(|d| d.path == device) else {
            return reply.err(CmdError::not_found(format!("no device {device}")));
        };
        if !d.paired {
            return self.pair(device, reply);
        }
        let under_way = self.acting.pairing.as_ref().or(self
            .acting
            .pairing_again
            .as_ref()
            .map(|again| &again.device));
        if let Some(busy) = under_way {
            return reply.err(CmdError::new("busy", format!("pairing {busy} first")));
        }
        let Some(adapter) = s.adapter.clone() else {
            return reply.err(CmdError::not_found("no Bluetooth adapter".into()));
        };
        self.acting.clear_marks(&device);
        self.acting.busy.insert(device.clone(), Busy::Removing);
        self.acting.pairing_again = Some(PairingAgain {
            device: device.clone(),
            name: d.name.clone(),
            step: Step::Removing,
            until: Instant::now() + LOOK_FOR,
        });
        let removing = remove_device(self.conn.clone(), adapter, device.clone());
        self.spawn_call(Act::RemovedToPairAgain(device), reply, removing);
    }

    pub(super) fn removed_to_pair_again(
        &mut self,
        device: String,
        outcome: Result<(), CallError>,
        reply: Reply,
    ) {
        self.acting.busy.remove(&device);
        let search = self
            .acting
            .pairing_again
            .as_mut()
            .filter(|again| again.device == device);
        match outcome {
            Ok(()) => {
                if let Some(again) = search {
                    again.step = Step::Looking;
                }
                reply.ok(json!({}));
            }
            Err(error) => {
                log::info!("bluetooth: forget {device} to pair it again: {error}");
                if search.is_some() {
                    self.acting.pairing_again = None;
                }
                let text = "Couldn't forget it";
                self.acting.fail_row(device.clone(), text);
                self.acting.forgot_us.insert(device);
                reply.err(CmdError::new("failed", text.into()));
            }
        }
    }

    pub(crate) fn pair_again_once_back(&mut self, s: &Read) {
        if s.state != "on" {
            self.acting.pairing_again = None;
            return;
        }
        if !self.shown || self.acting.pairing.is_some() {
            return;
        }
        let Some(again) = self.acting.pairing_again.take_if(|again| again.is_back(s)) else {
            return;
        };
        self.pair(again.device, Reply::none());
    }

    pub(super) fn stop_pairing_again(&mut self) {
        self.acting.pairing_again = None;
    }
}
