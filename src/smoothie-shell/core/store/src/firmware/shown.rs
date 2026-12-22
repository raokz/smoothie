use std::time::SystemTime;

use serde_json::Value;
use serde_json::json;

use crate::firmware::description;
use crate::firmware::device::Device;
use crate::firmware::device::Kind;
use crate::firmware::history::LastResult;
use crate::firmware::machine::Machine;
use crate::firmware::naming;
use crate::firmware::release::Release;
use crate::firmware::skipped::Failures;
use crate::firmware::waiting::FirmwareWaiting;
use crate::pages;

const INSTALL: &str = "install";
const NO_UPDATES_FOR_LINUX: &str =
    "This computer's maker doesn't publish firmware updates for Linux";

#[derive(Clone, Debug, PartialEq)]
pub(super) struct FirmwareUpdate {
    pub(super) device: Device,
    pub(super) release: Release,
}

#[derive(Debug, Default)]
pub(super) struct FwupdState {
    pub(super) devices: Vec<Device>,
    pub(super) updates: Vec<FirmwareUpdate>,
    pub(super) checked: Option<SystemTime>,
    pub(super) last_result: Option<LastResult>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reading {
    Underway,
    Ready,
    Unavailable,
}

impl Reading {
    fn as_str(self) -> &'static str {
        match self {
            Reading::Underway => "reading",
            Reading::Ready => "ready",
            Reading::Unavailable => "unavailable",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Offered {
    pub(super) update: FirmwareUpdate,
    pub(super) skipped: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Firmware {
    pub(crate) rows: Vec<Value>,
    pub(crate) summary: Value,
    pub(super) offered: Vec<Offered>,
    pub(super) checked: Option<SystemTime>,
}

impl FwupdState {
    #[must_use]
    pub(super) fn offers(&self, kind: Kind) -> bool {
        self.updates
            .iter()
            .any(|update| update.device.kind() == kind)
    }

    #[must_use]
    fn maker_note(&self) -> Option<&'static str> {
        self.checked?;
        let published = self
            .devices
            .iter()
            .any(|device| device.kind() == Kind::SystemFirmware && device.has_lvfs_metadata());
        (!published).then_some(NO_UPDATES_FOR_LINUX)
    }
}

impl Firmware {
    #[must_use]
    pub(crate) fn reading() -> Firmware {
        Firmware::nothing_known(Reading::Underway)
    }

    #[must_use]
    pub(super) fn unavailable() -> Firmware {
        Firmware::nothing_known(Reading::Unavailable)
    }

    fn nothing_known(reading: Reading) -> Firmware {
        let mut firmware = Firmware::shown(
            &FwupdState::default(),
            Machine::default(),
            &Failures::default(),
        );
        firmware.summary["state"] = json!(reading.as_str());
        firmware
    }

    #[must_use]
    pub(crate) fn waiting(&self) -> FirmwareWaiting {
        FirmwareWaiting::of(&self.offered)
    }

    #[must_use]
    pub(super) fn shown(state: &FwupdState, machine: Machine, failures: &Failures) -> Firmware {
        let mut shown: Vec<&FirmwareUpdate> = state
            .updates
            .iter()
            .filter(|update| is_shown(update, machine))
            .collect();
        shown.sort_by_cached_key(|update| naming::plain_name(&update.device).to_lowercase());
        let offered: Vec<Offered> = shown
            .into_iter()
            .map(|update| Offered {
                skipped: failures.skips(&update.device.id, &update.release.version),
                update: update.clone(),
            })
            .collect();
        let rows: Vec<Value> = offered.iter().map(row).collect();
        let summary = json!({
            "state": Reading::Ready.as_str(),
            "count": FirmwareWaiting::of(&offered).count,
            "checked": state.checked.map(pages::unix_seconds),
            "last_result": state.last_result.as_ref().map(|result| json!({
                "device": result.device,
                "name": result.name,
                "ok": result.ok,
                "at": pages::unix_seconds(result.at),
            })),
            "maker_note": state.maker_note(),
        });
        Firmware {
            rows,
            summary,
            offered,
            checked: state.checked,
        }
    }
}

fn is_shown(update: &FirmwareUpdate, machine: Machine) -> bool {
    let device = &update.device;
    let hidden_key = device.kind() == Kind::OwnerKey && machine.smoothie_keys;
    device.can_be_offered() && !update.release.asks_the_user && !hidden_key
}

fn row(offered: &Offered) -> Value {
    let Offered { update, skipped } = offered;
    let FirmwareUpdate { device, release } = update;
    let unavailable = device.unavailable();
    let action = (unavailable.is_none() && !skipped).then_some(INSTALL);
    json!({
        "id": device.id,
        "name": naming::plain_name(device),
        "from": device.version,
        "to": release.version,
        "summary": release.summary,
        "notes": description::paragraphs(&release.description),
        "size": release.size,
        "urgent": release.is_urgent(),
        "restart": device.restart().as_str(),
        "unavailable": unavailable,
        "skipped": skipped,
        "action": action,
    })
}
