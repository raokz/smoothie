use serde_json::Value;
use serde_json::json;

use super::super::hands_free::Hold;
use super::super::lines::Found;
use super::*;

fn told() -> Value {
    json!({
        "key": "0|com.example.incall|1",
        "state": "ringing",
        "name": "Alice",
        "number": "+15550100",
        "hands_free": true,
        "can": ["decline"],
    })
}

fn plain(held: &Held) -> View {
    held.view(
        &Mine {
            ready: &|_| false,
            doing: None,
            closing: None,
        },
        None,
    )
}

fn ready(device: &str) -> bool {
    device == "one"
}

const KEY: &str = "0|com.example.incall|1";

fn mine(taking: bool) -> Mine<'static> {
    doing(taking.then_some(Errand::Answer), "one")
}

fn doing(errand: Option<Errand>, device: &'static str) -> Mine<'static> {
    Mine {
        ready: &ready,
        doing: errand.map(|errand| Doing {
            errand,
            device,
            key: KEY,
        }),
        closing: None,
    }
}

fn here(device: &str, key: &str) -> Here {
    Here {
        device: device.to_owned(),
        device_name: "Pixel".to_owned(),
        key: key.to_owned(),
        call: DeviceCall::read(&told(), 0).unwrap().answered(1),
        address: "40:DE:00:00:00:01".to_owned(),
        found: Found {
            gateway: "/t/ag1".to_owned(),
            call: "/t/ag1/call1".to_owned(),
            waiting: false,
        },
        muted: true,
        hold: Hold::Made,
        generation: 1,
        watcher: None,
    }
}

#[test]
fn an_active_call_keeps_its_clock_when_told_again_without_one() {
    let mut held = Held::default();
    let active = json!({"key": "k", "state": "active", "name": "A"});
    held.heard("d", "Phone", DeviceCall::read(&active, 10).unwrap());
    held.heard("d", "Phone", DeviceCall::read(&active, 50).unwrap());
    assert_eq!(plain(&held).call.unwrap().since_s, 10);
}

#[test]
fn a_device_holds_several_calls_and_the_ringing_one_shows() {
    let mut held = Held::default();
    let active = json!({"key": "a", "state": "active", "name": "A"});
    held.heard("one", "Pixel", DeviceCall::read(&active, 0).unwrap());
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    assert_eq!(plain(&held).call.unwrap().name, "Alice");
    held.ended("one", "0|com.example.incall|1");
    assert_eq!(plain(&held).call.unwrap().key, "a");
    held.ended("one", "a");
    assert_eq!(plain(&held), View::default());
}

#[test]
fn a_full_set_from_a_device_drops_the_calls_it_no_longer_lists() {
    let mut held = Held::default();
    let active = json!({"key": "a", "state": "active", "name": "A"});
    held.heard("one", "Pixel", DeviceCall::read(&active, 0).unwrap());
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    held.heard("two", "Tab", DeviceCall::read(&active, 0).unwrap());
    held.keep_only("one", &HashSet::from(["a".to_owned()]));
    assert_eq!(plain(&held).call.unwrap().name, "A");
    held.ended("two", "a");
    assert_eq!(plain(&held).account, "Pixel");
}

#[test]
fn a_note_shows_in_the_dict_until_the_next_call_packet() {
    let mut held = Held::default();
    held.heard("d", "Phone", DeviceCall::read(&told(), 0).unwrap());
    held.noted("d", "other", "no_answer");
    assert!(plain(&held).call.unwrap().note.is_none());
    held.noted("d", "0|com.example.incall|1", "open_here");
    let dict = plain(&held).dict();
    assert_eq!(
        String::try_from(dict["note"].try_clone().unwrap()).unwrap(),
        "open_here"
    );
    held.heard("d", "Phone", DeviceCall::read(&told(), 0).unwrap());
    assert!(!plain(&held).dict().contains_key("note"));
}

#[test]
fn a_device_that_unlinks_or_is_forgotten_loses_its_call() {
    let mut held = Held::default();
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    held.heard("two", "Tab", DeviceCall::read(&told(), 0).unwrap());
    held.keep_linked(&HashSet::from(["two".to_owned()]));
    assert_eq!(plain(&held).account, "Tab");
    held.drop_device("two");
    assert_eq!(plain(&held), View::default());
}

#[test]
fn answer_shows_for_a_ringing_call_of_a_phone_that_is_ready() {
    let mut held = Held::default();
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    assert!(held.view(&mine(false), None).own.answer);
    assert!(!plain(&held).own.answer);
    assert!(!held.view(&mine(true), None).own.answer);
    assert_eq!(
        held.view(&mine(true), None).own.errand,
        Some(Errand::Answer)
    );
    held.heard("two", "Tab", DeviceCall::read(&told(), 0).unwrap());
    let shown = held.view(&mine(false), None);
    assert_eq!(shown.account, "Tab");
    assert!(!shown.own.answer);
}

#[test]
fn a_call_being_ended_from_here_says_so_and_offers_no_answer() {
    let mut held = Held::default();
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    let view = held.view(&doing(Some(Errand::End), "one"), None);
    assert_eq!(view.own.errand, Some(Errand::End));
    assert!(!view.own.answer);
    let dict = view.call.unwrap().dict(view.own);
    assert!(bool::try_from(dict["ending"].try_clone().unwrap()).unwrap());
}

#[test]
fn a_call_being_answered_here_offers_no_end_of_its_own() {
    let mut held = Held::default();
    let mut bare = told();
    bare["can"] = json!([]);
    held.heard("one", "Pixel", DeviceCall::read(&bare, 0).unwrap());
    assert!(!held.view(&mine(true), None).own.ends);
    assert!(held.view(&doing(Some(Errand::End), "one"), None).own.ends);
}

#[test]
fn a_call_the_laptop_hung_up_stays_ending_and_leaves_other_calls_as_they_were() {
    let mut held = Held::default();
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    let closing = |device: &'static str| Mine {
        closing: Some((device, KEY)),
        ..mine(false)
    };
    let own = held.view(&closing("one"), None).own;
    assert_eq!(own.errand, Some(Errand::End));
    assert!(!own.answer);
    let other = held.view(&closing("two"), None).own;
    assert!(other.errand.is_none() && other.answer && other.ends);
}

#[test]
fn another_call_shown_during_an_errand_is_neither_being_answered_nor_ended() {
    let mut held = Held::default();
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    for errand in [Errand::Answer, Errand::End] {
        let own = held.view(&doing(Some(errand), "two"), None).own;
        assert!(own.errand.is_none() && !own.answer && !own.ends);
    }
}

#[test]
fn a_hands_free_call_of_a_ready_phone_can_be_ended_from_here_whatever_its_buttons() {
    let mut held = Held::default();
    let mut bare = told();
    bare["can"] = json!([]);
    held.heard("one", "Pixel", DeviceCall::read(&bare, 0).unwrap());
    let view = held.view(&mine(false), None);
    assert!(view.own.ends);
    let dict = view.call.unwrap().dict(view.own);
    assert!(bool::try_from(dict["decline"].try_clone().unwrap()).unwrap());
    let unready = plain(&held);
    assert!(!unready.own.ends);
    let dict = unready.call.unwrap().dict(unready.own);
    assert!(!bool::try_from(dict["decline"].try_clone().unwrap()).unwrap());
}

#[test]
fn a_second_ringing_call_cannot_be_answered_while_one_is_here_and_is_not_here_itself() {
    let mut held = Held::default();
    let first = json!({"key": "a", "state": "active", "name": "A"});
    held.heard("one", "Pixel", DeviceCall::read(&first, 0).unwrap());
    let taken = here("one", "a");
    let view = held.view(&mine(false), Some(&taken));
    assert!(view.own.here.is_some());
    assert_eq!(view.call.as_ref().unwrap().phase, Phase::Active);
    assert_eq!(view.call.as_ref().unwrap().since_s, 1);
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    let view = held.view(&mine(false), Some(&taken));
    assert_eq!(view.call.as_ref().unwrap().name, "Alice");
    assert!(view.own.here.is_none());
    assert!(!view.own.answer);
}

#[test]
fn a_ringing_call_cannot_be_answered_here_while_the_phone_has_an_active_call() {
    let mut held = Held::default();
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    assert!(held.view(&mine(false), None).own.answer);
    let active = json!({"key": "a", "state": "active", "name": "A"});
    held.heard("one", "Pixel", DeviceCall::read(&active, 0).unwrap());
    let view = held.view(&mine(false), None);
    assert_eq!(view.call.as_ref().unwrap().name, "Alice");
    assert!(!view.own.answer);
    assert!(held.has_call("one"));
    assert!(!held.has_call("two"));
}

#[test]
fn a_call_here_still_shows_when_the_phone_link_dropped_its_notification() {
    let held = Held::default();
    let taken = here("one", "a");
    let view = held.view(&mine(false), Some(&taken));
    assert!(view.own.here.is_some());
    assert_eq!(view.call.unwrap().name, "Alice");
    assert_eq!(view.account, "Pixel");
}

#[test]
fn the_newest_active_call_of_a_device_is_its_active_key() {
    let mut held = Held::default();
    let active = |key: &str| json!({"key": key, "state": "active"});
    held.heard("one", "Pixel", DeviceCall::read(&active("a"), 0).unwrap());
    held.heard("one", "Pixel", DeviceCall::read(&active("b"), 0).unwrap());
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    assert_eq!(held.active_key("one").as_deref(), Some("b"));
    assert_eq!(held.active_key("two"), None);
}

#[test]
fn a_device_knows_which_keys_it_holds() {
    let mut held = Held::default();
    held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
    assert!(held.has_key("one", "0|com.example.incall|1"));
    assert!(!held.has_key("one", "other"));
    assert!(!held.has_key("two", "0|com.example.incall|1"));
}
