#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::os::unix::net::UnixDatagram;
use std::time::Duration;

use common::power::copy_recorded_laptop;
use common::{Core, eventually, snap};
use serde_json::{Value, json};
use smoothie_core_proto::client::Client;
use smoothie_core_proto::{FromCore, Role};

const WITHIN: Duration = Duration::from_secs(5);
const TOPIC: &str = "power.inhibitors";
const LEFT_TO_A_LIVE_CORE: &str = "sleep is due; an observing core leaves it";

fn observing_core() -> Core {
    let core = Core::start(&["--modules", "power", "--observe"]);
    eventually(WITHIN, || snap(&core.socket(), TOPIC)["held"].is_array());
    core
}

fn hold(client: &mut Client, args: Value) -> u64 {
    client.call("power.inhibit", args).unwrap().unwrap()["id"]
        .as_u64()
        .unwrap()
}

fn refusal(client: &mut Client, verb: &str, args: Value) -> String {
    client.call(verb, args).unwrap().unwrap_err().code
}

fn front_door(core: &Core, words: &[&str]) {
    UnixDatagram::unbound()
        .unwrap()
        .send_to(words.join("\0").as_bytes(), core.front())
        .unwrap();
}

#[test]
fn a_hold_is_listed_changed_and_ends_when_released_or_when_its_client_goes() {
    let core = observing_core();
    let mut holder = core.client(Role::Ctl);
    let id = hold(
        &mut holder,
        json!({"what": ["sleep"], "why": "2 sessions at work"}),
    );
    assert_eq!(
        snap(&core.socket(), TOPIC),
        json!({
            "held": [{"id": id, "what": ["sleep"], "why": "2 sessions at work"}],
            "lid": false,
        })
    );
    let same = hold(
        &mut holder,
        json!({"id": id, "what": ["sleep", "lid"], "why": "1 session at work"}),
    );
    assert_eq!(same, id);
    assert_eq!(snap(&core.socket(), TOPIC)["lid"], true);
    hold(
        &mut holder,
        json!({"id": id, "what": ["sleep"], "why": "1 session at work", "icon": "smoothie-ext-claude"}),
    );
    assert_eq!(
        snap(&core.socket(), TOPIC)["held"][0]["icon"],
        "smoothie-ext-claude"
    );
    hold(
        &mut holder,
        json!({"id": id, "what": ["sleep"], "why": "1 session at work"}),
    );
    assert!(snap(&core.socket(), TOPIC)["held"][0].get("icon").is_none());

    let mut other = core.client(Role::Ctl);
    assert_eq!(
        refusal(&mut other, "power.release", json!({"id": id})),
        "not_found"
    );
    holder
        .call("power.release", json!({"id": id}))
        .unwrap()
        .unwrap();
    assert_eq!(snap(&core.socket(), TOPIC)["held"], json!([]));

    hold(&mut other, json!({"what": ["sleep"], "why": "a download"}));
    drop(other);
    eventually(WITHIN, || snap(&core.socket(), TOPIC)["held"] == json!([]));
}

#[test]
fn a_hold_names_what_it_holds_and_why_a_client_has_a_few_and_only_core_speaks_for_the_lid() {
    let core = observing_core();
    let mut client = core.client(Role::Ctl);
    for args in [
        json!({"what": ["lid"], "why": "x"}),
        json!({"what": ["sleep", "screen"], "why": "x"}),
        json!({"what": ["sleep"], "why": "  "}),
        json!({"what": ["sleep"]}),
        json!({"what": ["sleep"], "why": "x", "icon": ""}),
        json!({"what": ["sleep"], "why": "x", "icon": "../../secret"}),
        json!({"what": ["sleep"], "why": "x", "icon": "/usr/share/icons/a.svg"}),
        json!({"what": ["sleep"], "why": "x", "icon": 3}),
    ] {
        assert_eq!(
            refusal(&mut client, "power.inhibit", args.clone()),
            "bad_request",
            "{args}"
        );
    }
    assert_eq!(
        refusal(&mut client, "power.lid_shut_held", json!({})),
        "denied"
    );
    let a_few = json!({"what": ["sleep"], "why": "one of many"});
    for _ in 0..8 {
        hold(&mut client, a_few.clone());
    }
    assert_eq!(refusal(&mut client, "power.inhibit", a_few), "denied");
}

#[test]
fn idle_sleep_with_nothing_held_sleeps_and_waits_while_held() {
    let core = observing_core();
    let mut holder = core.client(Role::Ctl);
    hold(&mut holder, json!({"what": ["sleep"], "why": "at work"}));
    front_door(&core, &["send", "power", "idle-sleep"]);
    eventually(WITHIN, || snap(&core.socket(), TOPIC)["due"] == "idle");
    assert!(!core.log().contains(LEFT_TO_A_LIVE_CORE));
    front_door(&core, &["send", "power", "back"]);
    eventually(WITHIN, || snap(&core.socket(), TOPIC)["due"].is_null());
    drop(holder);
    eventually(WITHIN, || snap(&core.socket(), TOPIC)["held"] == json!([]));
    front_door(&core, &["send", "power", "idle-sleep"]);
    eventually(WITHIN, || core.log().contains(LEFT_TO_A_LIVE_CORE));
}

#[test]
fn a_low_battery_sleeps_even_while_held() {
    let scratch = std::env::temp_dir().join(format!("smoothie-core-holds-{}", std::process::id()));
    common::remove_dir_if_present(&scratch);
    let (root, state) = (scratch.join("root"), scratch.join("state"));
    copy_recorded_laptop(&root, &state);
    let uevent = root.join("sys/class/power_supply/BAT1/uevent");
    let nearly_empty = std::fs::read_to_string(&uevent)
        .unwrap()
        .replace("STATUS=Charging", "STATUS=Discharging")
        .replace("CHARGE_NOW=2607000", "CHARGE_NOW=165000")
        .replace("CAPACITY=79", "CAPACITY=5");
    std::fs::write(&uevent, nearly_empty).unwrap();
    let core = core_on(&root, &state);
    let mut holder = core.client(Role::Ctl);
    hold(&mut holder, json!({"what": ["sleep"], "why": "at work"}));
    front_door(&core, &["send", "power", "idle-sleep"]);
    eventually(WITHIN, || core.log().contains(LEFT_TO_A_LIVE_CORE));
    drop(core);
    common::remove_dir_if_present(&scratch);
}

fn core_on(root: &std::path::Path, state: &std::path::Path) -> Core {
    let core = Core::start_with(
        &["--modules", "power", "--observe"],
        &[
            ("SMOOTHIE_SYSROOT", root.to_str().unwrap()),
            ("SMOOTHIE_POWER_STATE_DIR", state.to_str().unwrap()),
        ],
    );
    eventually(WITHIN, || snap(&core.socket(), TOPIC)["held"].is_array());
    core
}

#[test]
fn the_power_key_sleeps_with_a_battery_and_opens_the_power_menu_without() {
    let scratch = std::env::temp_dir().join(format!("smoothie-core-key-{}", std::process::id()));
    common::remove_dir_if_present(&scratch);
    let (root, state) = (scratch.join("root"), scratch.join("state"));
    copy_recorded_laptop(&root, &state);

    let laptop = core_on(&root, &state);
    front_door(&laptop, &["send", "power", "key"]);
    eventually(WITHIN, || laptop.log().contains(LEFT_TO_A_LIVE_CORE));
    drop(laptop);

    std::fs::remove_dir_all(root.join("sys/class/power_supply/BAT1")).unwrap();
    let desktop = core_on(&root, &state);
    let mut ui = desktop.client(Role::Ui);
    ui.sub(&["ui"]).unwrap().unwrap();
    front_door(&desktop, &["send", "power", "key"]);
    ui.wait_for(WITHIN, |m| {
        matches!(m, FromCore::Ev { ev, data, .. }
            if ev == "ui.toggle" && data["panel"] == "session")
    })
    .unwrap();
    assert!(!desktop.log().contains(LEFT_TO_A_LIVE_CORE));
    drop(desktop);
    common::remove_dir_if_present(&scratch);
}
