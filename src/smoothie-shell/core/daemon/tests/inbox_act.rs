#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use common::demo::{Follow, MethodCall, Setup, whatsapp};
use common::{Core, LONG_WAIT, eventually};
use serde_json::{Value, json};
use smoothie_core_proto::Role;

const THREAD: &str = "inbox.thread/Demo/alice@demo";
const CHAT: &str = "inbox.chat/Demo/alice@demo";
const PEEK: &str = "inbox.chats/peek";
const SEARCH: &str = "inbox.chats/all/80/search/e";

fn alice(more: &Value) -> Value {
    let mut args = json!({"service": "Demo", "chat": "alice@demo"});
    for (key, value) in more.as_object().unwrap() {
        args[key] = value.clone();
    }
    args
}

fn opening_reads_fetches_and_says_it_is_viewed(ui: &mut Follow) {
    ui.until(10, "thread", |f| f.ids(THREAD).len() == 11);
    ui.until(10, "photo fetched", |f| {
        f.row(THREAD, "m4")["media"]
            .as_str()
            .is_some_and(|p| p.ends_with("smoothie-inbox-demo-status.png"))
    });
    ui.until(10, "marked read", |f| {
        f.row(PEEK, "Demo/alice@demo")["count"] == "0"
    });
}

fn a_sent_message_shows_at_once_and_becomes_the_daemons(ui: &mut Follow) {
    let sent = ui
        .client
        .call("inbox.send", alice(&json!({"text": "On my way"})))
        .unwrap()
        .unwrap();
    let id = sent["result"].as_str().unwrap().to_string();
    ui.until(2, "put in at once", |f| {
        f.row(THREAD, "sending-1")["status"] == 0
    });
    assert_eq!(ui.row(THREAD, "sending-1")["text"], "On my way");
    ui.until(5, "the daemon's copy", |f| {
        f.ids(THREAD).last() == Some(&id) && !f.ids(THREAD).contains(&"sending-1".to_string())
    });
    ui.until(5, "delivered", |f| f.row(THREAD, &id)["status"] == 2);
    let refused = ui
        .client
        .call("inbox.send", alice(&json!({"text": "  "})))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.code, "bad_request");
}

fn a_reaction_and_mark_read_reach_the_daemon(ui: &mut Follow) {
    ui.client
        .call(
            "inbox.react",
            alice(&json!({"message": "m8", "emoji": "🎉"})),
        )
        .unwrap()
        .unwrap();
    ui.until(5, "reacted", |f| f.row(THREAD, "m8")["reacted"] == "🎉");
    let marked = ui
        .client
        .call(
            "inbox.mark_read",
            json!({"service": "Demo", "chat": "trek@demo"}),
        )
        .unwrap()
        .unwrap();
    assert_eq!(marked, json!({"result": null}));
    ui.until(5, "trek read", |f| {
        f.row(PEEK, "Demo/trek@demo")["count"] == "0"
    });
}

fn set_pinned(ui: &mut Follow, chat: &str, pinned: bool) {
    ui.client
        .call(
            "inbox.pin",
            json!({"service": "Demo", "chat": chat, "pinned": pinned}),
        )
        .unwrap()
        .unwrap();
}

fn found_chats_follow_pins_and_messages_and_no_other_chat_joins(ui: &mut Follow) {
    ui.client.sub(&[SEARCH]).unwrap().unwrap();
    ui.until(5, "found", |f| !f.ids(SEARCH).is_empty());
    let found = ui.ids(SEARCH);
    assert_eq!(found, ["Demo/alice@demo", "Demo/trek@demo"]);
    set_pinned(ui, "trek@demo", true);
    ui.until(5, "the pinned chat first", |f| {
        f.ids(SEARCH) == ["Demo/trek@demo", "Demo/alice@demo"]
    });
    set_pinned(ui, "trek@demo", false);
    ui.until(5, "back by time", |f| f.ids(SEARCH) == found);
    for (chat, text) in [("bo@demo", "Not searched for"), ("trek@demo", "Packed")] {
        ui.client
            .call(
                "inbox.send",
                json!({"service": "Demo", "chat": chat, "text": text}),
            )
            .unwrap()
            .unwrap();
    }
    ui.until(5, "the sent message's chat on top", |f| {
        f.ids(SEARCH) == ["Demo/trek@demo", "Demo/alice@demo"]
            && f.row(SEARCH, "Demo/trek@demo")["line"] == "You: Packed"
    });
    ui.client.unsub(&[SEARCH]).unwrap();
}

fn status_is_viewed_and_muted(ui: &mut Follow, setup: &Setup) -> zbus::Connection {
    ui.client
        .call("ui.shown", json!({"surfaces": ["messages"]}))
        .unwrap()
        .unwrap();
    let whatsapp = setup.rt.block_on(whatsapp(&setup.bus.address));
    ui.until(5, "status", |f| {
        f.row("inbox.status", "WhatsApp/alice@x")["unseen"] == true
    });
    for (verb, args) in [
        (
            "inbox.view_status",
            json!({"service": "WhatsApp", "id": "p2"}),
        ),
        (
            "inbox.mute_status",
            json!({"service": "WhatsApp", "sender": "alice@x", "muted": true}),
        ),
        (
            "inbox.mute_status",
            json!({"service": "WhatsApp", "sender": "bo@x", "muted": false}),
        ),
    ] {
        ui.client.call(verb, args).unwrap().unwrap();
    }
    ui.until(5, "muted", |f| {
        f.row("inbox.status", "WhatsApp/alice@x")["muted"] == true
            && f.row("inbox.status", "WhatsApp/bo@x")["muted"] == false
    });
    let mine = ui
        .client
        .call(
            "inbox.view_status",
            json!({"service": "WhatsApp", "id": "p3"}),
        )
        .unwrap()
        .unwrap_err();
    assert_eq!(mine.code, "not_found");
    whatsapp
}

fn closing_the_chat_says_nothing_is_viewed(ui: &mut Follow, setup: &Setup) {
    ui.client.unsub(&[THREAD, CHAT]).unwrap();
    eventually(LONG_WAIT, || told(&setup.calls(), "Viewing", r#"("",)"#));
}

fn told(calls: &[MethodCall], member: &str, args: &str) -> bool {
    calls
        .iter()
        .any(|call| call.member == member && call.args == args)
}

#[test]
fn the_demo_daemon_is_acted_on() {
    let setup = Setup::start();
    let core = Core::start_with(
        &["--modules", "inbox"],
        &[("DBUS_SESSION_BUS_ADDRESS", setup.bus.address.as_str())],
    );
    let mut ui = Follow::new(&core, Role::Ui, &[THREAD, CHAT, PEEK, "inbox.status"]);
    opening_reads_fetches_and_says_it_is_viewed(&mut ui);
    a_sent_message_shows_at_once_and_becomes_the_daemons(&mut ui);
    a_reaction_and_mark_read_reach_the_daemon(&mut ui);
    found_chats_follow_pins_and_messages_and_no_other_chat_joins(&mut ui);
    let _whatsapp = status_is_viewed_and_muted(&mut ui, &setup);
    closing_the_chat_says_nothing_is_viewed(&mut ui, &setup);
    let calls = setup.calls();
    for (member, args) in [
        ("MarkRead", r#"("alice@demo",)"#),
        ("Viewing", r#"("alice@demo",)"#),
        ("SendText", r#"("alice@demo", "On my way", "", true)"#),
        ("React", r#"("alice@demo", "m8", "🎉")"#),
        ("MarkRead", r#"("trek@demo",)"#),
        ("ViewStatus", r#"("p2",)"#),
        ("MuteStatus", r#"("alice@x", true)"#),
        ("MuteStatus", r#"("bo@x", false)"#),
    ] {
        assert!(told(&calls, member, args), "{member}{args}: {calls:?}");
    }
}
