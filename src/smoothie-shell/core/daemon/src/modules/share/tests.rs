use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::asking_app::{Asked, FRESH_FOR};
use super::offer::{Offer, OfferedWindow, Size, Target};
use super::screens::Screens;
use super::workspaces::Shown;
use crate::util::desktop::AppIndex;

fn offer() -> Offer {
    Offer {
        windows: vec![
            OfferedWindow {
                handle: 412,
                address: "0x55a1b8f0".into(),
                class: "zen".into(),
            },
            OfferedWindow {
                handle: 9,
                address: "0x55a1c3e0".into(),
                class: "com.mitchellh.ghostty".into(),
            },
        ],
        screens: vec!["eDP-1".into(), "DP-2".into()],
    }
}

fn laptop(screen: &str) -> Option<Size> {
    (screen == "eDP-1").then_some(Size {
        width: 1800,
        height: 1125,
    })
}

#[test]
fn a_screen_or_window_must_be_one_offered() {
    let offer = offer();
    assert_eq!(
        offer
            .chosen(&json!({"kind": "screen", "output": "DP-2"}), laptop)
            .ok(),
        Some(Target::Screen("DP-2".into()))
    );
    assert_eq!(
        offer
            .chosen(&json!({"kind": "window", "handle": 9}), laptop)
            .ok(),
        Some(Target::Window(9))
    );
    for refused in [
        json!({"kind": "screen", "output": "HDMI-A-1"}),
        json!({"kind": "window", "handle": 10}),
        json!({"kind": "window", "handle": -1}),
        json!({"kind": "workspace", "num": 2}),
        json!({}),
    ] {
        assert!(offer.chosen(&refused, laptop).is_err(), "{refused}");
    }
}

#[test]
fn a_region_is_rounded_and_kept_on_its_screen() {
    let area = json!({"kind": "region", "output": "eDP-1", "x": -10.4, "y": 100.6,
                      "w": 2000, "h": 50.2});
    assert_eq!(
        offer().chosen(&area, laptop).ok(),
        Some(Target::Region {
            screen: "eDP-1".into(),
            x: 0,
            y: 101,
            width: 1800,
            height: 50,
        })
    );
}

#[test]
fn a_region_past_the_top_left_is_cut_there_not_moved() {
    let area = json!({"kind": "region", "output": "eDP-1", "x": -100, "y": -20,
                      "w": 200, "h": 70});
    assert_eq!(
        offer().chosen(&area, laptop).ok(),
        Some(Target::Region {
            screen: "eDP-1".into(),
            x: 0,
            y: 0,
            width: 100,
            height: 50,
        })
    );
}

#[test]
fn a_region_with_no_size_is_refused() {
    for area in [
        json!({"kind": "region", "output": "eDP-1", "x": 1800, "y": 0, "w": 40, "h": 40}),
        json!({"kind": "region", "output": "eDP-1", "x": 10, "y": 10, "w": 0.2, "h": 40}),
        json!({"kind": "region", "output": "eDP-1", "x": 10, "y": 10, "w": "wide", "h": 40}),
    ] {
        assert!(offer().chosen(&area, laptop).is_err(), "{area}");
    }
}

#[test]
fn a_region_on_a_screen_gone_since_is_refused() {
    let area = json!({"kind": "region", "output": "DP-2", "x": 0, "y": 0, "w": 9, "h": 9});
    assert!(offer().chosen(&area, |_| None).is_err());
}

fn overview(monitor: &str, active: i64) -> Value {
    json!({
        "monitor": monitor, "focused": true, "width": 1800, "height": 1125, "active": active,
        "workspaces": [
            {"num": 1, "label": "1", "new": false, "windows": [
                {"address": "0x55A1B8F0", "x": 10, "y": 40, "w": 1000, "h": 1000, "in_view": true},
                {"address": "0x55a1c3e0", "x": 1020, "y": 40, "w": 700, "h": 500, "in_view": true},
                {"address": "0x55a1ffff", "class": "org.gnome.Nautilus", "x": 0, "y": 0, "w": 10, "h": 10, "in_view": true}]},
            {"num": 2, "label": "2", "new": false, "windows": [
                {"address": "0x55a1c3e0", "x": 3000, "y": 40, "w": 700, "h": 500, "in_view": false}]},
            {"num": 3, "label": "3", "new": false, "windows": []},
            {"num": 4, "label": "+", "new": true, "windows": []}
        ]
    })
}

#[test]
fn screens_show_windows_in_view_and_mark_those_opened_since() {
    let rows = Screens::of(vec![overview("eDP-1", 1)]).rows(&offer(), &AppIndex::default());
    let spaces = rows[0]["workspaces"].as_array().unwrap();
    assert_eq!(
        spaces.len(),
        1,
        "empty and new workspaces are left out: {spaces:?}"
    );
    let handles: Vec<&Value> = spaces[0]["windows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|window| &window["handle"])
        .collect();
    assert_eq!(handles, [&json!(412), &json!(9), &Value::Null]);
    assert_eq!(spaces[0]["windows"][1]["app"], "com.mitchellh.ghostty");
    assert_eq!(spaces[0]["windows"][1]["late"], Value::Null);
    assert_eq!(spaces[0]["windows"][2]["late"], true);
    assert_eq!(spaces[0]["windows"][2]["app"], "org.gnome.Nautilus");
}

#[test]
fn the_active_workspace_stays_even_when_empty() {
    let rows = Screens::of(vec![overview("eDP-1", 3)]).rows(&offer(), &AppIndex::default());
    let nums: Vec<&Value> = rows[0]["workspaces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|space| &space["num"])
        .collect();
    assert_eq!(nums, [&json!(1), &json!(3)]);
    assert_eq!(
        Screens::of(vec![overview("eDP-1", 3)]).size_of("eDP-1"),
        Some(Size {
            width: 1800,
            height: 1125
        })
    );
}

fn shown(active: &[(&str, i64)], focused: &str) -> Shown {
    Shown {
        active: active
            .iter()
            .map(|(name, n)| ((*name).to_string(), *n))
            .collect(),
        focused: Some(focused.to_string()),
    }
}

#[test]
fn nothing_moves_back_when_nothing_moved() {
    let before = shown(&[("eDP-1", 1), ("DP-2", 5)], "eDP-1");
    assert!(before.workspaces_to_bring_back(&before).is_empty());
}

#[test]
fn the_focused_screen_comes_back_last() {
    let before = shown(&[("eDP-1", 1), ("DP-2", 5)], "eDP-1");
    let now = shown(&[("eDP-1", 3), ("DP-2", 6)], "DP-2");
    assert_eq!(
        before.workspaces_to_bring_back(&now),
        [("DP-2".to_string(), 5), ("eDP-1".to_string(), 1)]
    );
}

#[test]
fn focus_moving_alone_is_brought_back() {
    let before = shown(&[("eDP-1", 1), ("DP-2", 5)], "eDP-1");
    let now = shown(&[("eDP-1", 1), ("DP-2", 5)], "DP-2");
    assert_eq!(
        before.workspaces_to_bring_back(&now),
        [("eDP-1".to_string(), 1)]
    );
}

#[test]
fn a_call_names_a_pick_begun_near_it() {
    let began = Instant::now();
    let asked = |at| Asked { pid: 7, at };
    assert!(asked(began).names_a_pick_begun(began));
    assert!(asked(began + Duration::from_secs(1)).names_a_pick_begun(began));
    assert!(!asked(began + FRESH_FOR + Duration::from_secs(1)).names_a_pick_begun(began));
    let later = began + FRESH_FOR + Duration::from_secs(1);
    assert!(!asked(began).names_a_pick_begun(later));
}
