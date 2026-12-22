use serde::{Deserialize, Serialize};

use super::firmware::Firmware;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum State {
    #[default]
    Off,
    SetupMode,
    Pending,
    SwitchOff,
    On,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Enrolled {
    No,
    Earlier,
    ThisBoot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(super) struct Installed {
    pub(super) image: bool,
    pub(super) sbctl: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(super) struct Machine {
    #[serde(flatten)]
    pub(super) installed: Installed,
    pub(super) enrolled: Enrolled,
    pub(super) other_os: bool,
    pub(super) finished: bool,
    #[serde(default = "signed_where_not_told")]
    pub(super) fwupd: bool,
}

fn signed_where_not_told() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum LeftToSign {
    #[default]
    Nothing,
    FwupdLoader,
    BootFiles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    pub(super) state: State,
    pub(super) other_os: bool,
    pub(super) left_to_sign: LeftToSign,
    pub(super) sbctl: bool,
}

impl Seen {
    #[must_use]
    pub(super) fn unfinished(self) -> bool {
        self.left_to_sign == LeftToSign::BootFiles
    }

    #[must_use]
    pub(super) fn fwupd_unsigned(self) -> bool {
        self.left_to_sign == LeftToSign::FwupdLoader
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StateRead {
    pub(super) firmware: Firmware,
    pub(super) seen: Option<Seen>,
}

#[must_use]
pub(super) fn state_of(firmware: Firmware, machine: Machine) -> Option<Seen> {
    let keys_in = machine.enrolled != Enrolled::No;
    let Installed { image, sbctl } = machine.installed;
    if !image || (!sbctl && !keys_in) {
        return None;
    }
    let state = if firmware.secure_boot? {
        State::On
    } else {
        match machine.enrolled {
            Enrolled::ThisBoot => State::Pending,
            Enrolled::Earlier | Enrolled::No if firmware.setup_mode => State::SetupMode,
            Enrolled::Earlier => State::SwitchOff,
            Enrolled::No => State::Off,
        }
    };
    Some(Seen {
        state,
        other_os: machine.other_os,
        left_to_sign: left_to_sign(keys_in, machine),
        sbctl,
    })
}

fn left_to_sign(keys_in: bool, machine: Machine) -> LeftToSign {
    if !keys_in {
        LeftToSign::Nothing
    } else if !machine.finished {
        LeftToSign::BootFiles
    } else if !machine.fwupd {
        LeftToSign::FwupdLoader
    } else {
        LeftToSign::Nothing
    }
}
