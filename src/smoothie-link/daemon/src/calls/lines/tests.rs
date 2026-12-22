use super::*;

const ADDRESS: &str = "40:DE:00:00:00:01";

fn gateway(path: &str, address: &str) -> Part {
    Part {
        path: path.to_owned(),
        address: Some(address.to_owned()),
        call: None,
    }
}

fn call(path: &str, state: &str, number: &str) -> Part {
    Part {
        path: path.to_owned(),
        address: None,
        call: Some(Line {
            state: state.to_owned(),
            number: number.to_owned(),
        }),
    }
}

fn ringing(number: &str, alone: bool) -> Wanted<'_> {
    Wanted {
        ringing: true,
        number,
        alone,
    }
}

fn live(number: &str, alone: bool) -> Wanted<'_> {
    Wanted {
        ringing: false,
        number,
        alone,
    }
}

fn matching(parts: &[Part], address: &str, number: &str) -> Option<Found> {
    ringing(number, true).find(parts, address)
}

fn rig() -> Vec<Part> {
    vec![
        gateway("/t/ag1", "40:de:00:00:00:02"),
        call("/t/ag1/call1", "incoming", "+15550100"),
        gateway("/t/ag2", ADDRESS),
        call("/t/ag2/call1", "incoming", "+15550101"),
    ]
}

#[test]
fn a_call_is_matched_through_its_phones_gateway_by_address() {
    let found = matching(&rig(), ADDRESS, "+15550101").expect("a call");
    assert_eq!(found.gateway, "/t/ag2");
    assert_eq!(found.call, "/t/ag2/call1");
    assert!(matching(&rig(), ADDRESS, "").is_some());
}

#[test]
fn a_gateway_for_an_address_is_found_with_or_without_a_call() {
    assert!(has_gateway(&rig(), ADDRESS));
    assert!(has_gateway(
        &[gateway("/t/ag2", ADDRESS)],
        "40:de:00:00:00:01"
    ));
    assert!(!has_gateway(&rig(), "40:DE:00:00:00:09"));
    assert!(!has_gateway(&[], ADDRESS));
}

#[test]
fn a_waiting_call_matches_and_is_marked_waiting() {
    let parts = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "waiting", "+1 555 0100"),
    ];
    let found = matching(&parts, ADDRESS, "5550100").expect("a call");
    assert!(found.waiting);
    assert!(
        !matching(&rig(), ADDRESS, "+15550101")
            .expect("a call")
            .waiting
    );
}

#[test]
fn a_phone_has_a_call_while_any_call_hangs_under_its_gateway() {
    let parts = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "active", ""),
    ];
    assert!(any_call(&parts, ADDRESS));
    assert!(!any_call(&parts[..1], ADDRESS));
    assert!(!any_call(&parts, "40:DE:00:00:00:09"));
}

#[test]
fn a_ringing_call_was_answered_on_the_phone_when_it_is_listed_answered() {
    let wanted = ringing("5550101", false);
    let answered = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "active", "+15550101"),
    ];
    let found = wanted
        .answered_since(&answered, ADDRESS)
        .expect("the answered call");
    assert_eq!(found.call, "/t/ag1/call1");
    assert!(wanted.answered_since(&rig(), ADDRESS).is_none());
    assert!(wanted.answered_since(&answered[..1], ADDRESS).is_none());
    let on_hold = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "held", "+15550101"),
    ];
    assert!(wanted.answered_since(&on_hold, ADDRESS).is_some());
    let left_over = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "disconnected", "+15550101"),
    ];
    assert!(wanted.answered_since(&left_over, ADDRESS).is_none());
    assert!(
        live("5550101", true)
            .answered_since(&answered, ADDRESS)
            .is_none()
    );
}

#[test]
fn another_call_answered_on_the_phone_is_not_the_ringing_one_answered() {
    let another = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "active", "+15550199"),
    ];
    assert!(
        ringing("5550101", false)
            .answered_since(&another, ADDRESS)
            .is_none()
    );
    assert!(
        ringing("5550101", true)
            .answered_since(&another, ADDRESS)
            .is_none()
    );
    assert!(
        ringing("", false)
            .answered_since(&another, ADDRESS)
            .is_none()
    );
    assert!(
        ringing("", true)
            .answered_since(&another, ADDRESS)
            .is_some()
    );
    let unnamed = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "active", ""),
    ];
    assert!(
        ringing("5550101", false)
            .answered_since(&unnamed, ADDRESS)
            .is_none()
    );
    assert!(
        ringing("5550101", true)
            .answered_since(&unnamed, ADDRESS)
            .is_some()
    );
}

#[test]
fn the_live_call_wanted_is_the_phones_one_call_that_is_not_ringing() {
    let parts = vec![
        gateway("/t/ag2", ADDRESS),
        call("/t/ag2/call1", "active", ""),
        call("/t/ag2/call2", "waiting", "+15550101"),
    ];
    let live = live("", true);
    let found = live.find(&parts, ADDRESS).expect("the active call");
    assert_eq!(found.gateway, "/t/ag2");
    assert_eq!(found.call, "/t/ag2/call1");
    assert!(live.answered_since(&parts, ADDRESS).is_none());
    assert!(live.find(&rig(), ADDRESS).is_none());
    for state in ["held", "dialing", "alerting"] {
        let one = vec![gateway("/t/ag2", ADDRESS), call("/t/ag2/call1", state, "")];
        assert!(live.find(&one, ADDRESS).is_some(), "{state}");
    }
    let over = vec![
        gateway("/t/ag2", ADDRESS),
        call("/t/ag2/call1", "disconnected", ""),
    ];
    assert!(live.find(&over, ADDRESS).is_none());
    let ringing = ringing("+15550101", false);
    assert_eq!(ringing.find(&parts, ADDRESS).unwrap().call, "/t/ag2/call2");
    assert_eq!(gateway_of(&parts, ADDRESS).as_deref(), Some("/t/ag2"));
}

#[test]
fn of_several_live_calls_the_one_with_the_number_or_the_one_active_is_wanted() {
    let two = vec![
        gateway("/t/ag2", ADDRESS),
        call("/t/ag2/call1", "held", "+15550101"),
        call("/t/ag2/call2", "active", "+15550102"),
    ];
    let held = live("5550101", false).find(&two, ADDRESS);
    assert_eq!(held.unwrap().call, "/t/ag2/call1");
    let active = live("", true).find(&two, ADDRESS);
    assert_eq!(active.unwrap().call, "/t/ag2/call2");
    let merged = vec![
        gateway("/t/ag2", ADDRESS),
        call("/t/ag2/call1", "active", ""),
        call("/t/ag2/call2", "active", ""),
    ];
    assert!(live("", true).find(&merged, ADDRESS).is_none());
}

#[test]
fn a_live_call_that_may_be_another_one_is_never_wanted() {
    let held = vec![
        gateway("/t/ag2", ADDRESS),
        call("/t/ag2/call1", "held", "+15550101"),
    ];
    assert!(live("5550199", true).find(&held, ADDRESS).is_none());
    assert!(live("", false).find(&held, ADDRESS).is_none());
    assert!(live("", true).find(&held, ADDRESS).is_some());
    assert!(live("5550101", false).find(&held, ADDRESS).is_some());
    let unnamed = vec![
        gateway("/t/ag2", ADDRESS),
        call("/t/ag2/call1", "active", ""),
    ];
    assert!(live("5550101", true).find(&unnamed, ADDRESS).is_some());
    assert!(live("5550101", false).find(&unnamed, ADDRESS).is_none());
}

#[test]
fn only_a_ringing_call_matches() {
    let parts = vec![
        gateway("/t/ag2", ADDRESS),
        call("/t/ag2/call1", "active", ""),
        call("/t/ag2/call2", "held", ""),
    ];
    assert_eq!(matching(&parts, ADDRESS, ""), None);
    assert_eq!(matching(&rig(), "40:DE:00:00:00:09", ""), None);
    assert_eq!(matching(&[gateway("/t/ag2", ADDRESS)], ADDRESS, ""), None);
}

#[test]
fn a_gateway_is_not_a_prefix_of_another_gateways_calls() {
    let parts = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag10/call1", "incoming", ""),
    ];
    assert_eq!(matching(&parts, ADDRESS, ""), None);
}

#[test]
fn a_call_with_a_number_matches_only_that_number() {
    let parts = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "incoming", "+1 555 0100"),
        call("/t/ag1/call2", "incoming", "+1 555 0199"),
    ];
    assert_eq!(
        matching(&parts, ADDRESS, "5550199").expect("a call").call,
        "/t/ag1/call2"
    );
    assert_eq!(matching(&parts, ADDRESS, "5550123"), None);
    assert_eq!(matching(&rig(), ADDRESS, "5550100"), None);
}

#[test]
fn a_ringing_call_that_may_be_another_one_is_never_wanted() {
    let named = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "incoming", "+1 555 0100"),
    ];
    assert!(ringing("", false).find(&named, ADDRESS).is_none());
    assert!(ringing("", true).find(&named, ADDRESS).is_some());
    assert!(ringing("5550199", true).find(&named, ADDRESS).is_none());
    let unnamed = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "incoming", ""),
    ];
    assert!(ringing("5550100", false).find(&unnamed, ADDRESS).is_none());
    assert!(ringing("5550100", true).find(&unnamed, ADDRESS).is_some());
}

#[test]
fn a_call_without_a_number_matches_only_when_it_is_the_one_ringing() {
    let parts = vec![
        gateway("/t/ag1", ADDRESS),
        call("/t/ag1/call1", "incoming", "+1 555 0100"),
        call("/t/ag1/call2", "incoming", "+1 555 0199"),
    ];
    assert_eq!(matching(&parts, ADDRESS, ""), None);
    assert_eq!(
        matching(&parts[..2], ADDRESS, "").expect("a call").call,
        "/t/ag1/call1"
    );
}
