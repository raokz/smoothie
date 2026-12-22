#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use common::{Core, LONG_WAIT, eventually, snap};
use serde_json::{Value, json};
use smoothie_core_proto::client::{CallError, Client};
use smoothie_core_proto::{FromCore, Role, ToCore};

const NO_HYPRLAND: (&str, &str) = ("HYPRLAND_INSTANCE_SIGNATURE", "no-hyprland-in-share-tests");
const PICKED: &str = "picked";

fn start(extra: &[&str]) -> Core {
    let mut args = vec!["--modules", "share"];
    args.extend_from_slice(extra);
    Core::start_with(&args, &[NO_HYPRLAND])
}

fn offer() -> Value {
    json!({
        "windows": [{"handle": 412, "address": "0x55c4", "class": "zen"}],
        "screens": ["eDP-1"],
    })
}

fn pick_now(client: &mut Client) -> Result<Value, CallError> {
    client.call("share.pick", offer()).unwrap()
}

fn pick(client: &mut Client) {
    client
        .send(&ToCore::Cmd {
            id: Some(PICKED.into()),
            verb: "share.pick".into(),
            args: offer(),
        })
        .unwrap();
}

fn picked(client: &mut Client) -> Result<Value, String> {
    let reply = client
        .wait_for(LONG_WAIT, |msg| match msg {
            FromCore::Ok { id, .. } | FromCore::Err { id: Some(id), .. } => id == PICKED,
            _ => false,
        })
        .expect("the pick is answered in time");
    match reply {
        FromCore::Ok { data, .. } => Ok(data.into_owned()),
        FromCore::Err { code, .. } => Err(code.into_owned()),
        other => panic!("{other:?}"),
    }
}

fn rows(core: &Core) -> Vec<Value> {
    snap(&core.socket(), "prompts").as_array().unwrap().clone()
}

#[track_caller]
fn asking(core: &Core) -> Value {
    let mut found = Value::Null;
    eventually(LONG_WAIT, || {
        found = rows(core)
            .into_iter()
            .find(|row| row["kind"] == "share")
            .unwrap_or_default();
        !found.is_null()
    });
    found
}

#[track_caller]
fn no_row_left(core: &Core) {
    eventually(LONG_WAIT, || rows(core).is_empty());
}

fn answer(ui: &mut Client, row: &Value, target: &Value) -> Result<Value, CallError> {
    ui.call("prompt.answer", json!({"id": row["id"], "target": target}))
        .unwrap()
}

#[test]
fn it_picks_only_for_a_ctl_client_with_a_ui_and_where_it_may_act() {
    let core = start(&[]);
    let mut asker = core.client(Role::Ctl);
    let refused = pick_now(&mut asker).unwrap_err();
    assert_eq!(refused.code, "unavailable");
    let mut ui = core.client(Role::Ui);
    assert_eq!(pick_now(&mut ui).unwrap_err().code, "denied");

    let observing = start(&["--observe"]);
    let _ui = observing.client(Role::Ui);
    let refused = pick_now(&mut observing.client(Role::Ctl)).unwrap_err();
    assert_eq!(refused.code, "denied");
}

#[test]
fn a_picked_screen_goes_back_to_the_caller_and_the_row_goes() {
    let core = start(&[]);
    let mut ui = core.client(Role::Ui);
    let mut asker = core.client(Role::Ctl);
    pick(&mut asker);
    let row = asking(&core);
    assert_eq!(row["requester"], Value::Null);
    answer(&mut ui, &row, &json!({"kind": "screen", "output": "eDP-1"})).unwrap();
    assert_eq!(
        picked(&mut asker),
        Ok(json!({"target": {"kind": "screen", "output": "eDP-1"}}))
    );
    no_row_left(&core);
}

#[test]
fn a_target_not_offered_is_refused_and_the_row_stays() {
    let core = start(&[]);
    let mut ui = core.client(Role::Ui);
    let mut asker = core.client(Role::Ctl);
    pick(&mut asker);
    let row = asking(&core);
    for target in [
        json!({"kind": "window", "handle": 7}),
        json!({"kind": "screen", "output": "DP-9"}),
    ] {
        assert!(answer(&mut ui, &row, &target).is_err(), "{target}");
    }
    assert_eq!(asking(&core)["id"], row["id"]);
    answer(&mut ui, &row, &json!({"kind": "window", "handle": 412})).unwrap();
    assert_eq!(
        picked(&mut asker).unwrap()["target"],
        json!({"kind": "window", "handle": 412})
    );
}

#[test]
fn a_second_pick_is_refused_while_one_is_up() {
    let core = start(&[]);
    let _ui = core.client(Role::Ui);
    let mut first = core.client(Role::Ctl);
    pick(&mut first);
    asking(&core);
    let refused = pick_now(&mut core.client(Role::Ctl)).unwrap_err();
    assert_eq!(refused.code, "busy");
}

#[test]
fn a_dismissed_pick_is_canceled() {
    let core = start(&[]);
    let mut ui = core.client(Role::Ui);
    let mut asker = core.client(Role::Ctl);
    pick(&mut asker);
    let row = asking(&core);
    ui.call("prompt.cancel", json!({"id": row["id"]}))
        .unwrap()
        .unwrap();
    assert_eq!(picked(&mut asker), Err("canceled".into()));
    no_row_left(&core);
}

#[test]
fn a_caller_that_goes_away_takes_its_row_with_it() {
    let core = start(&[]);
    let mut ui = core.client(Role::Ui);
    let mut asker = core.client(Role::Ctl);
    pick(&mut asker);
    let row = asking(&core);
    drop(asker);
    no_row_left(&core);
    let late = answer(&mut ui, &row, &json!({"kind": "screen", "output": "eDP-1"})).unwrap_err();
    assert_eq!(late.code, "not_found");
    let mut again = core.client(Role::Ctl);
    pick(&mut again);
    asking(&core);
}
