use std::time::Duration;

use serde_json::json;

use super::super::Watcher;
use super::{Act, Busy, CALL_WITHIN, device_target};
use crate::mailbox::{CmdError, Reply};
use crate::util::bus_call::{self, CallError};

const PAIR_WITHIN: Duration = Duration::from_secs(150);

pub(super) enum PairEnd {
    Paired,
    Failed(CallError),
}

impl From<Result<(), CallError>> for PairEnd {
    fn from(outcome: Result<(), CallError>) -> PairEnd {
        match outcome {
            Ok(()) => PairEnd::Paired,
            Err(error) if error.short_name() == "AlreadyExists" => PairEnd::Paired,
            Err(error) => PairEnd::Failed(error),
        }
    }
}

fn pair_failure(error_name: &str) -> Option<&'static str> {
    match error_name {
        "AuthenticationCanceled" => None,
        "AuthenticationFailed" => Some("Pairing failed. Was the code right?"),
        "AuthenticationRejected" => Some("It turned the pairing down"),
        "AuthenticationTimeout" => Some("It didn't answer in time"),
        "ConnectionAttemptFailed" => Some("Couldn't reach it. Is it in pairing mode?"),
        _ => Some("Couldn't pair"),
    }
}

impl Watcher {
    pub(super) fn pair(&mut self, device: String, reply: Reply) {
        if let Some(pairing) = &self.acting.pairing {
            return reply.err(CmdError::new("busy", format!("pairing {pairing} first")));
        }
        self.acting.pairing = Some(device.clone());
        self.acting.pairing_again = None;
        self.acting.called_off = false;
        self.acting.busy.insert(device.clone(), Busy::Pairing);
        self.acting.clear_marks(&device);
        let conn = self.conn.clone();
        let path = device.clone();
        self.spawn_call(Act::Paired(device), reply, async move {
            bus_call::call(&conn, &device_target(&path), "Pair", &(), PAIR_WITHIN).await
        });
    }

    pub(super) fn paired(&mut self, device: String, end: PairEnd, reply: Reply) {
        self.acting.pairing = None;
        self.drop_prompt();
        self.acting.busy.remove(&device);
        let failure = match end {
            PairEnd::Paired => {
                reply.ok(json!({"paired": true}));
                self.trust(&device);
                return self.connect(device, Reply::none());
            }
            PairEnd::Failed(error) => {
                log::info!("bluetooth: pair {device}: {error}");
                pair_failure(error.short_name())
            }
        };
        if let Some(text) = failure {
            self.acting.fail_row(device, text);
        }
        reply.ok(json!({"paired": false, "error": failure}));
    }

    fn trust(&self, device: &str) {
        let conn = self.conn.clone();
        let path = device.to_string();
        self.ctx.spawn(async move {
            let target = device_target(&path);
            if let Err(error) =
                bus_call::set_flag(&conn, &target, "Trusted", true, CALL_WITHIN).await
            {
                log::info!("bluetooth: trust {path}: {error}");
            }
        });
    }

    pub(crate) fn cancel_pairing(&mut self) {
        self.drop_prompt();
        let Some(device) = self.acting.pairing.clone() else {
            return;
        };
        if self.acting.called_off {
            return;
        }
        self.acting.called_off = true;
        let conn = self.conn.clone();
        self.ctx.spawn(async move {
            let target = device_target(&device);
            if let Err(error) =
                bus_call::call(&conn, &target, "CancelPairing", &(), CALL_WITHIN).await
            {
                log::debug!("bluetooth: cancel pairing {device}: {error}");
            }
        });
    }
}
