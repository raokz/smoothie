use std::time::Duration;
use std::time::SystemTime;

use super::dock_target;
use crate::firmware::flags::HeldBack;
use crate::firmware::install::before;
use crate::firmware::install::before::Power;
use crate::firmware::install::before::Readiness;
use crate::firmware::install::code::Code;
use crate::firmware::install::code::Refusal;
use crate::firmware::install::target::InstallTarget;

const DAY: Duration = Duration::from_hours(24);

fn ready() -> Readiness {
    Readiness {
        pacman_running: false,
        undo_armed: false,
        power: Power::Battery {
            on_mains: true,
            percent: 80,
        },
        lid_shut: false,
    }
}

fn refusal(readiness: Readiness, target: &InstallTarget) -> Option<Refusal> {
    readiness.refusal(target, before::battery_minimum(None), SystemTime::now())
}

#[test]
fn a_ready_machine_on_mains_with_the_lid_open_is_not_refused() {
    let target = dock_target();
    assert_eq!(refusal(ready(), &target), None);
    let desktop = Readiness {
        power: Power::NoBattery,
        ..ready()
    };
    assert_eq!(refusal(desktop, &target), None);
}

#[test]
fn pacman_an_armed_undo_or_an_old_list_block_the_install() {
    let target = dock_target();
    for readiness in [
        Readiness {
            pacman_running: true,
            ..ready()
        },
        Readiness {
            undo_armed: true,
            ..ready()
        },
    ] {
        assert_eq!(refusal(readiness, &target).unwrap().code, Code::Blocked);
    }
    let old = InstallTarget {
        list_checked: SystemTime::now().checked_sub(DAY * 31),
        ..dock_target()
    };
    assert_eq!(refusal(ready(), &old).unwrap().code, Code::Blocked);
    let never_checked = InstallTarget {
        list_checked: None,
        ..dock_target()
    };
    assert_eq!(
        refusal(ready(), &never_checked).unwrap().code,
        Code::Blocked
    );
    let recent = InstallTarget {
        list_checked: SystemTime::now().checked_sub(DAY * 29),
        ..dock_target()
    };
    assert_eq!(refusal(ready(), &recent), None);
}

#[test]
fn power_refusals_reuse_the_rows_lines() {
    let target = dock_target();
    let unplugged = Readiness {
        power: Power::Battery {
            on_mains: false,
            percent: 90,
        },
        ..ready()
    };
    assert_eq!(
        refusal(unplugged, &target),
        Some(Refusal::held_back(HeldBack::NoCharger))
    );
    let low = Readiness {
        power: Power::Battery {
            on_mains: true,
            percent: 29,
        },
        ..ready()
    };
    assert_eq!(
        refusal(low, &target),
        Some(Refusal::held_back(HeldBack::LowBattery))
    );
    let shut = Readiness {
        lid_shut: true,
        ..ready()
    };
    let refused = refusal(shut, &target).unwrap();
    assert_eq!(refused.code, Code::Power);
    assert_eq!(refused.line, HeldBack::LidShut.line());
}

#[test]
fn the_battery_minimum_is_30_percent_or_fwupds_own_when_higher() {
    assert_eq!(before::battery_minimum(None), 30);
    assert_eq!(before::battery_minimum(Some(10)), 30);
    assert_eq!(before::battery_minimum(Some(50)), 50);
    let half = Readiness {
        power: Power::Battery {
            on_mains: true,
            percent: 45,
        },
        ..ready()
    };
    let refused = half.refusal(&dock_target(), 50, SystemTime::now());
    assert_eq!(refused, Some(Refusal::held_back(HeldBack::LowBattery)));
}

#[test]
fn an_undo_is_armed_only_while_the_history_names_one() {
    assert!(before::undo_is_armed(
        r#"{"points": [], "undoing": {"n": 13, "before": 16}}"#
    ));
    assert!(!before::undo_is_armed(r#"{"points": [], "undoing": null}"#));
    assert!(!before::undo_is_armed("not a history"));
}
