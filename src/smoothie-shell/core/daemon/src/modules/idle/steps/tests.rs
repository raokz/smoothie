use super::*;

const A_DESKTOPS_FILE: &str = "# Per machine, not in git. smoothie-core rewrites this from Settings > Lock & Sleep.

listener {
    timeout = 300
    on-timeout = smoothie-idle-dim dim screen
    on-resume = smoothie-idle-dim undim
}

listener {
    timeout = 303
    on-timeout = smoothie-idle-dim dim keyboard
    on-resume = smoothie-idle-dim undim
}

listener {
    timeout = 600
    on-timeout = playerctl -a status 2>/dev/null | grep -q Playing || loginctl lock-session
}

listener {
    timeout = 630
    on-timeout = playerctl -a status 2>/dev/null | grep -q Playing || hyprctl dispatch 'hl.dsp.dpms({ action = \"off\" })'
    on-resume = hyprctl dispatch 'hl.dsp.dpms({ action = \"on\" })' && smoothie-idle-dim undim
}

listener {
    timeout = 1800
    on-timeout = smoothie-idle-sleep
    on-resume = smoothie-shell-send send power back
}
";

fn laptop(setting: &IdleSetting) -> StepSets {
    StepSets::in_effect(setting, Machine::Physical, Supplies::BatteryAndCharger)
}

fn desktop(setting: &IdleSetting) -> StepSets {
    StepSets::in_effect(setting, Machine::Physical, Supplies::ChargerOnly)
}

fn on_battery(sets: StepSets) -> Steps {
    sets.of(PoweredBy::Battery).unwrap()
}

fn on_charger(sets: StepSets) -> Steps {
    sets.of(PoweredBy::Charger).unwrap()
}

fn on_battery_only(command: &str) -> String {
    format!("{} && ({command})", PoweredBy::Battery.check())
}

fn timeouts(text: &str) -> Vec<(u64, String)> {
    let mut found = Vec::new();
    let mut after = None;
    for line in text.lines().map(str::trim) {
        if let Some(seconds) = line.strip_prefix("timeout = ") {
            after = Some(seconds.parse().unwrap());
        } else if let Some(command) = line.strip_prefix("on-timeout = ") {
            found.push((after.take().unwrap(), command.to_string()));
        }
    }
    found
}

#[test]
fn a_desktop_has_only_the_charger_steps() {
    let sets = desktop(&IdleSetting::default());
    assert_eq!(
        sets.published(),
        json!({"on_charger": {"dim": 300, "lock": 600, "screen_off": 630, "sleep": 1800}})
    );
    assert_eq!(sets.of(PoweredBy::Battery), None);
    assert_eq!(sets.hypridle_text(), A_DESKTOPS_FILE);
}

#[test]
fn nothing_saved_on_a_laptop_gives_both_sets() {
    let sets = laptop(&IdleSetting::default());
    assert_eq!(
        sets.published(),
        json!({
            "on_battery": {"dim": 120, "lock": 300, "screen_off": 330, "sleep": 900},
            "on_charger": {"dim": 300, "lock": 600, "screen_off": 630, "sleep": 1800},
        })
    );
}

#[test]
fn the_sooner_time_waits_for_its_own_source_and_the_later_for_either() {
    let found = timeouts(&laptop(&IdleSetting::default()).hypridle_text());
    let at = |seconds: u64| -> Vec<&str> {
        found
            .iter()
            .filter(|(after, _)| *after == seconds)
            .map(|(_, command)| command.as_str())
            .collect()
    };
    assert_eq!(at(120), [on_battery_only(DIM_SCREEN)]);
    assert_eq!(at(123), [on_battery_only(DIM_KEYBOARD)]);
    assert_eq!(
        at(300),
        [DIM_SCREEN.to_string(), on_battery_only(LOCK_UNLESS_PLAYING)]
    );
    assert_eq!(at(600), [LOCK_UNLESS_PLAYING]);
    assert_eq!(at(900), [on_battery_only(SLEEP_UNLESS_HELD)]);
    assert_eq!(at(1800), ["smoothie-idle-sleep"]);
    assert_eq!(found.len(), 10);
}

#[test]
fn the_same_time_on_both_is_one_listener_for_either() {
    let same = IdleTimes {
        lock: Some(300),
        ..IdleTimes::default()
    };
    let found = timeouts(
        &laptop(&IdleSetting {
            on_battery: same,
            on_charger: same,
            ..IdleSetting::default()
        })
        .hypridle_text(),
    );
    let locks: Vec<&(u64, String)> = found
        .iter()
        .filter(|(_, command)| command.contains("lock-session"))
        .collect();
    assert_eq!(locks, [&(300, LOCK_UNLESS_PLAYING.to_string())]);
}

#[test]
fn a_step_never_taken_on_one_source_waits_for_the_other() {
    let found = timeouts(
        &laptop(&IdleSetting {
            on_charger: IdleTimes {
                sleep: Some(0),
                ..IdleTimes::default()
            },
            ..IdleSetting::default()
        })
        .hypridle_text(),
    );
    let sleeps: Vec<&(u64, String)> = found
        .iter()
        .filter(|(_, command)| command.contains("smoothie-idle-sleep"))
        .collect();
    assert_eq!(sleeps, [&(900, on_battery_only(SLEEP_UNLESS_HELD))]);
}

#[test]
fn the_source_is_asked_of_the_helper_by_its_installed_path() {
    let helper = smoothie_prefix::libexec().join("smoothie-powered-by");
    assert_eq!(
        PoweredBy::Charger.check(),
        format!("{} charger", helper.display())
    );
}

#[test]
fn times_saved_before_the_two_sets_count_for_both_until_a_set_has_its_own() {
    let setting = IdleSetting {
        both: IdleTimes {
            dim: Some(60),
            sleep: Some(0),
            ..IdleTimes::default()
        },
        on_charger: IdleTimes {
            dim: Some(240),
            ..IdleTimes::default()
        },
        ..IdleSetting::default()
    };
    let sets = laptop(&setting);
    assert_eq!(
        on_battery(sets).published(),
        json!({"dim": 60, "lock": 300, "screen_off": 330, "sleep": 0})
    );
    assert_eq!(
        on_charger(sets).published(),
        json!({"dim": 240, "lock": 600, "screen_off": 630, "sleep": 0})
    );
    assert_eq!(on_charger(desktop(&setting)).published()["dim"], 240);
}

#[test]
fn a_step_set_to_never_has_no_listener() {
    let sets = desktop(&IdleSetting {
        on_charger: IdleTimes {
            dim: Some(0),
            sleep: Some(0),
            ..IdleTimes::default()
        },
        ..IdleSetting::default()
    });
    let text = sets.hypridle_text();
    assert!(!text.contains("smoothie-idle-dim dim"));
    assert!(!text.contains("smoothie-idle-sleep"));
    assert!(text.contains("timeout = 600"));
    assert_eq!(on_charger(sets).published()["dim"], 0);
}

#[test]
fn a_later_step_cannot_come_before_an_earlier_one() {
    let today = on_battery(laptop(&IdleSetting::default()));
    assert_eq!(
        today.changed_by(&json!({"lock": 60})).unwrap_err().code,
        "bad_request"
    );
    let raised = today
        .changed_by(&json!({"dim": 600, "lock": 600, "screen_off": 900, "sleep": 0}))
        .unwrap();
    assert_eq!(
        raised.published(),
        json!({"dim": 600, "lock": 600, "screen_off": 900, "sleep": 0})
    );
    let without_dim = today.changed_by(&json!({"dim": 0, "lock": 60})).unwrap();
    assert_eq!(without_dim.published()["lock"], 60);
}

#[test]
fn a_set_asked_for_with_no_step_is_refused() {
    let today = on_charger(desktop(&IdleSetting::default()));
    for wrong in [json!({}), json!(300), json!({"later": 5})] {
        assert_eq!(
            today.changed_by(&wrong).unwrap_err().code,
            "bad_request",
            "{wrong}"
        );
    }
}

#[test]
fn only_the_steps_that_move_are_written() {
    let today = on_battery(laptop(&IdleSetting::default()));
    let keys = |args: Value| -> Vec<&'static str> {
        today
            .changed_by(&args)
            .unwrap()
            .entries_changed_from(today)
            .into_iter()
            .map(|(key, _)| key)
            .collect()
    };
    assert_eq!(
        keys(json!({"dim": 1200, "lock": 1200, "screen_off": 1200, "sleep": 1200})),
        ["dim", "lock", "screen_off", "sleep"]
    );
    assert_eq!(keys(json!({"dim": 120, "sleep": 0})), ["sleep"]);
    assert!(keys(json!({"lock": 300})).is_empty());
}

#[test]
fn a_step_takes_whole_seconds_up_to_a_day() {
    let today = on_charger(desktop(&IdleSetting::default()));
    for wrong in [
        json!({"sleep": -1}),
        json!({"sleep": 1.5}),
        json!({"sleep": "5m"}),
        json!({"sleep": 86_401}),
    ] {
        assert_eq!(
            today.changed_by(&wrong).unwrap_err().code,
            "bad_request",
            "{wrong}"
        );
    }
}

#[test]
fn a_saved_value_out_of_range_falls_back_to_its_default() {
    let steps = on_charger(desktop(&IdleSetting {
        on_charger: IdleTimes {
            lock: Some(-5),
            screen_off: Some(999_999),
            ..IdleTimes::default()
        },
        ..IdleSetting::default()
    }));
    assert_eq!(steps.published()["lock"], 600);
    assert_eq!(steps.published()["screen_off"], 630);
}

#[test]
fn a_virtual_machine_never_sleeps_until_a_time_is_saved() {
    let virtual_machine = |setting: &IdleSetting| {
        StepSets::in_effect(setting, Machine::Virtual, Supplies::ChargerOnly)
    };
    let unsaved = virtual_machine(&IdleSetting::default());
    assert_eq!(
        on_charger(unsaved).published(),
        json!({"dim": 300, "lock": 600, "screen_off": 630, "sleep": 0})
    );
    assert!(!unsaved.hypridle_text().contains("smoothie-idle-sleep"));
    let saved = virtual_machine(&IdleSetting {
        on_charger: IdleTimes {
            sleep: Some(1200),
            ..IdleTimes::default()
        },
        ..IdleSetting::default()
    });
    assert_eq!(on_charger(saved).published()["sleep"], 1200);
    assert!(saved.hypridle_text().contains("smoothie-idle-sleep"));
    let out_of_range = virtual_machine(&IdleSetting {
        on_charger: IdleTimes {
            sleep: Some(999_999),
            ..IdleTimes::default()
        },
        ..IdleSetting::default()
    });
    assert_eq!(on_charger(out_of_range).published()["sleep"], 0);
}

#[test]
fn turning_sleep_on_in_a_virtual_machine_is_written() {
    let unsaved = on_charger(StepSets::in_effect(
        &IdleSetting::default(),
        Machine::Virtual,
        Supplies::ChargerOnly,
    ));
    let entries = unsaved
        .changed_by(&json!({"sleep": 1800}))
        .unwrap()
        .entries_changed_from(unsaved);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].0, "sleep");
}
