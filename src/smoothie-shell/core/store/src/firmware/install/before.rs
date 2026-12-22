use std::fs;
use std::path::Path;
use std::time::Duration;
use std::time::SystemTime;

use serde_json::Value;
use smoothie_power_state::battery::Batteries;
use smoothie_power_state::battery::POWER_SUPPLIES;
use smoothie_power_state::lid;
use smoothie_power_state::mains;

use crate::firmware::flags::HeldBack;
use crate::firmware::install::code::Refusal;
use crate::firmware::install::target::InstallTarget;
use crate::live;

const UPDATE_HISTORY: &str = "/var/lib/smoothie-boot/history.json";
const LID_ROOT: &str = "/";
const LIST_OLDEST: Duration = Duration::from_hours(30 * 24);
const LEAST_BATTERY_PERCENT: i64 = 30;

const PACMAN_RUNNING: &str = "Wait for the software update that's running to finish";
const UNDO_WAITING: &str = "Restart to finish the undo, or choose Don't Undo, first";
const LIST_TOO_OLD: &str = "The list of firmware updates is over a month old. Check again first";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Power {
    NoBattery,
    Battery { on_mains: bool, percent: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Readiness {
    pub(super) pacman_running: bool,
    pub(super) undo_armed: bool,
    pub(super) power: Power,
    pub(super) lid_shut: bool,
}

impl Readiness {
    #[must_use]
    pub(super) fn read() -> Readiness {
        Readiness {
            pacman_running: live::pacman_is_running(),
            undo_armed: fs::read_to_string(UPDATE_HISTORY).is_ok_and(|text| undo_is_armed(&text)),
            power: Power::read(Path::new(POWER_SUPPLIES)),
            lid_shut: lid::is_shut(Path::new(LID_ROOT)),
        }
    }

    #[must_use]
    pub(super) fn refusal(
        &self,
        target: &InstallTarget,
        battery_minimum: i64,
        now: SystemTime,
    ) -> Option<Refusal> {
        if self.pacman_running {
            return Some(Refusal::blocked(PACMAN_RUNNING));
        }
        if self.undo_armed {
            return Some(Refusal::blocked(UNDO_WAITING));
        }
        if list_is_too_old(target.list_checked, now) {
            return Some(Refusal::blocked(LIST_TOO_OLD));
        }
        self.power_refusal(battery_minimum)
    }

    fn power_refusal(&self, battery_minimum: i64) -> Option<Refusal> {
        if let Power::Battery { on_mains, percent } = self.power {
            if !on_mains {
                return Some(Refusal::held_back(HeldBack::NoCharger));
            }
            if percent < battery_minimum {
                return Some(Refusal::held_back(HeldBack::LowBattery));
            }
        }
        self.lid_shut.then(|| Refusal::held_back(HeldBack::LidShut))
    }
}

impl Power {
    fn read(power_supplies: &Path) -> Power {
        match Batteries::read(power_supplies) {
            None => Power::NoBattery,
            Some(batteries) => Power::Battery {
                on_mains: mains::is_online(power_supplies),
                percent: batteries.percent(),
            },
        }
    }
}

#[must_use]
pub(super) fn battery_minimum(fwupd_threshold: Option<i64>) -> i64 {
    fwupd_threshold.map_or(LEAST_BATTERY_PERCENT, |threshold| {
        threshold.max(LEAST_BATTERY_PERCENT)
    })
}

#[must_use]
pub(super) fn undo_is_armed(history: &str) -> bool {
    serde_json::from_str::<Value>(history)
        .ok()
        .is_some_and(|history| history.get("undoing").is_some_and(Value::is_object))
}

fn list_is_too_old(checked: Option<SystemTime>, now: SystemTime) -> bool {
    let Some(checked) = checked else {
        return true;
    };
    now.duration_since(checked)
        .is_ok_and(|age| age > LIST_OLDEST)
}
