use std::path::PathBuf;

use super::firmware::Firmware;
use super::state::{self, Machine, StateRead};
use crate::mailbox::CmdError;
use crate::util;
use crate::util::root_socket::{self, PASSWORD_ASK_WITHIN, READ_WITHIN, RootFailure, Wording};

const SOCKET: &str = "run/smoothie/secureboot.sock";
const STATUS: &str = "status";
const ENROLL: &str = "enroll";
const FAILED: &str = "failed";
const HELPER_FAILED: &str = "failed: ";
const HELPER_REFUSED: &str = "refused: ";
const HELPER_KEYS_IN: &str = "failed: the keys went in, but ";
const HELPER_FIRMWARE_UPDATES: &str = "failed: firmware updates: ";
const TURNED_ON: &str = "Secure Boot wasn't turned on";
const FWUPD_NOT_READY: &str = "fwupd's loader isn't ready";
const WORDING: Wording = Wording {
    not_set_up: "Secure Boot can't be turned on from here until the next update.",
    denied: "Secure Boot wasn't turned on: not allowed.",
    unanswered: "Secure Boot didn't answer. Try again in a moment.",
};

pub(super) struct RootHalf {
    root: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stopped {
    BeforeTheKeys,
    WithBootFilesLeft,
    AtFwupdsLoader,
}

#[derive(Debug)]
pub(super) struct EnrollFailure {
    pub(super) error: CmdError,
    pub(super) stopped: Stopped,
}

impl From<CmdError> for EnrollFailure {
    fn from(error: CmdError) -> EnrollFailure {
        EnrollFailure {
            error,
            stopped: Stopped::BeforeTheKeys,
        }
    }
}

impl RootHalf {
    #[must_use]
    pub(super) fn of_system() -> RootHalf {
        RootHalf::at(util::system_root())
    }

    #[must_use]
    pub(super) fn at(root: PathBuf) -> RootHalf {
        RootHalf { root }
    }

    pub(super) fn firmware(&self) -> Result<Firmware, CmdError> {
        Firmware::read(&self.root).map_err(|unreadable| {
            CmdError::new(
                FAILED,
                format!("Secure Boot couldn't be checked: {unreadable}."),
            )
        })
    }

    pub(super) fn state(&self) -> Result<StateRead, CmdError> {
        let firmware = self.firmware()?;
        if !firmware.has_secure_boot() {
            return Ok(StateRead {
                firmware,
                seen: None,
            });
        }
        let machine = self.machine()?;
        Ok(StateRead {
            firmware,
            seen: state::state_of(firmware, machine),
        })
    }

    pub(super) fn machine(&self) -> Result<Machine, CmdError> {
        let told = root_socket::told(&self.root.join(SOCKET), STATUS, READ_WITHIN)
            .map_err(|failure| in_words(&failure, "Secure Boot couldn't be checked"))?;
        serde_json::from_str(&told).map_err(|error| {
            CmdError::new(FAILED, format!("Secure Boot couldn't be checked: {error}."))
        })
    }

    pub(super) fn enroll(&self) -> Result<(), EnrollFailure> {
        root_socket::asked(&self.root.join(SOCKET), ENROLL, PASSWORD_ASK_WITHIN)
            .map_err(|failure| enroll_failure(&failure))
    }
}

fn enroll_failure(failure: &RootFailure) -> EnrollFailure {
    let RootFailure::Refused(reason) = failure else {
        return EnrollFailure::from(failure.to_cmd_error(&WORDING));
    };
    if let Some(said) = reason.strip_prefix(HELPER_FIRMWARE_UPDATES) {
        return EnrollFailure {
            error: said_in_words(FWUPD_NOT_READY, said),
            stopped: Stopped::AtFwupdsLoader,
        };
    }
    EnrollFailure {
        error: in_words(failure, TURNED_ON),
        stopped: if reason.starts_with(HELPER_KEYS_IN) {
            Stopped::WithBootFilesLeft
        } else {
            Stopped::BeforeTheKeys
        },
    }
}

fn in_words(failure: &RootFailure, outcome: &str) -> CmdError {
    let RootFailure::Refused(reason) = failure else {
        return failure.to_cmd_error(&WORDING);
    };
    match reason
        .strip_prefix(HELPER_FAILED)
        .or_else(|| reason.strip_prefix(HELPER_REFUSED))
    {
        Some(said) => said_in_words(outcome, said),
        None => failure.to_cmd_error(&WORDING),
    }
}

fn said_in_words(outcome: &str, said: &str) -> CmdError {
    CmdError::new(
        FAILED,
        format!("{outcome}: {}.", said.trim_end_matches('.')),
    )
}
