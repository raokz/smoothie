use serde_json::json;

use super::line;

#[test]
fn a_screen_is_named_by_its_connector() {
    let answer = json!({"target": {"kind": "screen", "output": "eDP-1"}});
    assert_eq!(line(&answer).as_deref(), Some("[SELECTION]/screen:eDP-1\n"));
}

#[test]
fn a_window_is_named_by_its_handle_and_never_remembered() {
    let answer = json!({"target": {"kind": "window", "handle": 412}, "remember": true});
    assert_eq!(line(&answer).as_deref(), Some("[SELECTION]/window:412\n"));
}

#[test]
fn a_region_is_placed_on_its_screen() {
    let answer = json!({"target": {"kind": "region", "output": "DP-2", "x": 20, "y": 40,
                                   "w": 800, "h": 600}});
    assert_eq!(
        line(&answer).as_deref(),
        Some("[SELECTION]/region:DP-2@20,40,800,600\n")
    );
}

#[test]
fn an_answer_that_names_nothing_prints_nothing() {
    for answer in [
        json!({"target": {"kind": "screen", "output": ""}}),
        json!({"target": {"kind": "screen", "output": "eDP-1\n[SELECTION]/screen:x"}}),
        json!({"target": {"kind": "window"}}),
        json!({"target": {"kind": "region", "output": "eDP-1", "x": -4, "y": 0, "w": 1, "h": 1}}),
        json!({"target": {"kind": "workspace"}}),
        json!({}),
    ] {
        assert_eq!(line(&answer), None, "{answer}");
    }
}
