#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use common::Core;
use common::demo::{Follow, Setup};
use smoothie_core_proto::Role;

const BO_HEAD: &str = "inbox.chat/Demo/bo@demo";
const BO_THREAD: &str = "inbox.thread/Demo/bo@demo";
const ALICE_BY_NUMBER: &str = "inbox.chat/Demo/alice@number";

fn core_for(setup: &Setup) -> Core {
    Core::start_with(
        &["--modules", "inbox"],
        &[("DBUS_SESSION_BUS_ADDRESS", setup.bus.address.as_str())],
    )
}

fn head_name(ui: &Follow) -> String {
    ui.get(BO_HEAD)["chat"]["name"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[test]
fn a_chat_whose_get_chat_fails_opens_on_its_id_and_takes_its_name_when_asked_again() {
    let mut setup = Setup::start();
    setup.demo_does("chat-fails");
    let core = core_for(&setup);
    let mut ui = Follow::new(&core, Role::Ui, &[BO_HEAD, BO_THREAD]);
    ui.until(10, "the stand-in head", |f| {
        f.get(BO_HEAD)["loading"] == false && head_name(f) == "bo"
    });
    assert_eq!(ui.get(BO_HEAD)["missing"], false);
    ui.until(10, "bo's messages", |f| !f.ids(BO_THREAD).is_empty());
    setup.demo_does("chat-answers");
    ui.until(10, "bo's name", |f| head_name(f) == "Bo Lindqvist");
    let asked = setup
        .stop_demo_and_take_calls()
        .iter()
        .filter(|c| c.member == "GetChat" && c.args.contains("bo@demo"))
        .count();
    assert!(asked >= 2, "GetChat asked {asked} times");
}

#[test]
fn a_person_kept_under_another_chat_is_moved_there_without_loading_their_id() {
    let mut setup = Setup::start();
    let core = core_for(&setup);
    let mut ui = Follow::new(&core, Role::Ui, &[ALICE_BY_NUMBER]);
    ui.until(10, "the move", |f| {
        f.get(ALICE_BY_NUMBER)["moved_to"] == "alice@demo"
    });
    let calls = setup.stop_demo_and_take_calls();
    assert!(
        !calls
            .iter()
            .any(|c| c.member == "ListMessages" && c.args.contains("alice@number")),
        "{calls:?}"
    );
}
