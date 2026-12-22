use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::Instant;

use zbus::Connection;
use zbus::zvariant::ObjectPath;

use super::view::{ADAPTER, BLUEZ, DEVICE, Read};
use crate::mailbox::Reply;
use crate::util::bus_call::{self, CallError, Target};
use crate::util::expiring::Expiring;

mod commands;
mod discovery;
mod pair_again;
mod pairing;
mod prompt;
mod registration;

use pair_again::PairingAgain;
use prompt::Prompt;

const ERROR_LASTS: Duration = Duration::from_secs(8);
const CALL_WITHIN: Duration = Duration::from_secs(25);
const FORGOT_US: &str = "It forgot this computer";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Busy {
    Connecting,
    Disconnecting,
    Pairing,
    Removing,
}

impl Busy {
    fn label(self) -> &'static str {
        match self {
            Busy::Connecting => "Connecting…",
            Busy::Disconnecting => "Disconnecting…",
            Busy::Pairing => "Pairing…",
            Busy::Removing => "Forgetting…",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Busy::Connecting => "connecting",
            Busy::Disconnecting => "disconnecting",
            Busy::Pairing => "pairing",
            Busy::Removing => "forgetting",
        }
    }
}

pub(super) enum Act {
    Paired(String),
    RemovedToPairAgain(String),
    Connect(String),
    Disconnect(String),
    Forget,
    Power,
}

pub(super) struct Finished {
    act: Act,
    outcome: Result<(), CallError>,
    reply: Reply,
}

pub(super) struct Acting {
    busy: BTreeMap<String, Busy>,
    row_errors: BTreeMap<String, Expiring>,
    forgot_us: BTreeSet<String>,
    pairing_again: Option<PairingAgain>,
    panel_error: Option<Expiring>,
    pairing: Option<String>,
    called_off: bool,
    prompt: Option<Prompt>,
    pub discovery: Option<String>,
    finished: mpsc::UnboundedSender<Finished>,
}

impl Acting {
    pub(super) fn new(finished: mpsc::UnboundedSender<Finished>) -> Acting {
        Acting {
            busy: BTreeMap::new(),
            row_errors: BTreeMap::new(),
            forgot_us: BTreeSet::new(),
            pairing_again: None,
            panel_error: None,
            pairing: None,
            called_off: false,
            prompt: None,
            discovery: None,
            finished,
        }
    }

    pub(super) fn next_expiry(&self) -> Option<Instant> {
        self.row_errors
            .values()
            .chain(&self.panel_error)
            .map(|error| error.until)
            .chain(self.pairing_again.as_ref().map(|again| again.until))
            .min()
    }

    pub(super) fn expire(&mut self, now: Instant) {
        self.row_errors.retain(|_, error| error.is_live(now));
        self.panel_error = self.panel_error.take().filter(|error| error.is_live(now));
        if let Some(again) = self.pairing_again.take_if(|again| again.until <= now) {
            self.panel_error = Some(Expiring::lasting(again.not_found(), ERROR_LASTS));
        }
    }

    pub(super) fn overlay(&self, state: &mut Value, rows: &mut [Value]) {
        if let Some(error) = &self.panel_error {
            state["error"] = error.text.clone().into();
        }
        if let Some(note) = self.pairing_again.as_ref().and_then(PairingAgain::note) {
            state["note"] = note.into();
            state["looking_again"] = true.into();
        }
        let prompted = self.prompt.as_ref().map(|p| p.device.as_str());
        for row in rows {
            let id = row["id"].as_str().unwrap_or_default().to_string();
            if let Some(busy) = self.busy.get(&id) {
                row["busy"] = busy.name().into();
                row["sub"] = if prompted == Some(id.as_str()) {
                    Value::Null
                } else {
                    busy.label().into()
                };
            } else if let Some(error) = self.row_errors.get(&id) {
                row["sub"] = error.text.clone().into();
                row["error"] = error.text.clone().into();
            } else if self.forgot_us.contains(&id) {
                row["sub"] = FORGOT_US.into();
                row["error"] = FORGOT_US.into();
                row["forgot"] = true.into();
            }
        }
    }

    pub(super) fn drop_stale_forgot_marks(&mut self, s: &Read) {
        self.forgot_us.retain(|path| {
            s.devices
                .iter()
                .any(|d| d.path == *path && d.paired && !d.connected)
        });
    }

    fn clear_marks(&mut self, device: &str) {
        self.row_errors.remove(device);
        self.forgot_us.remove(device);
        if self
            .pairing_again
            .as_ref()
            .is_some_and(|again| again.device == device)
        {
            self.pairing_again = None;
        }
    }

    fn fail_row(&mut self, device: String, text: &str) {
        self.row_errors
            .insert(device, Expiring::lasting(text.into(), ERROR_LASTS));
    }
}

async fn remove_device(conn: Connection, adapter: String, device: String) -> Result<(), CallError> {
    let target = Target {
        service: BLUEZ,
        path: &adapter,
        interface: ADAPTER,
    };
    let device =
        ObjectPath::try_from(device.as_str()).map_err(|error| CallError::Bus(error.into()))?;
    bus_call::call(&conn, &target, "RemoveDevice", &(device,), CALL_WITHIN).await
}

fn device_target(path: &str) -> Target<'_> {
    Target {
        service: BLUEZ,
        path,
        interface: DEVICE,
    }
}
