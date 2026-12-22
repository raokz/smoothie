use serde_json::{Value, json};
use tokio::time::Instant;

use super::recent::{HOLD, Moment, RecentViewers, Took};
use super::viewer::Viewer;

#[derive(Debug, PartialEq, Eq)]
pub struct Use {
    pub viewer: Viewer,
    pub on: Vec<String>,
}

pub fn add_use(uses: &mut Vec<Use>, viewer: Viewer, on: &[String]) {
    let Some(known) = uses.iter_mut().find(|known| known.viewer.key == viewer.key) else {
        uses.push(Use {
            viewer,
            on: on.to_vec(),
        });
        return;
    };
    if known.viewer.browser != viewer.browser {
        known.viewer.browser = None;
    }
    for device in on {
        if !known.on.contains(device) {
            known.on.push(device.clone());
        }
    }
}

#[derive(Debug)]
struct Entry {
    viewer: Viewer,
    on: Vec<String>,
    started: Moment,
    ended: Option<Moment>,
}

impl Entry {
    fn to_json(&self) -> Value {
        let mut app = self.viewer.to_json();
        app["since"] = json!(self.started.wall);
        app["live"] = json!(self.ended.is_none());
        app
    }
}

#[derive(Debug, Default)]
pub struct UseBoard {
    entries: Vec<Entry>,
    recent: RecentViewers,
}

impl UseBoard {
    pub fn update(&mut self, uses: &[Use], now: Moment) {
        self.name_sites(uses);
        for entry in &mut self.entries {
            match uses
                .iter()
                .find(|using| using.viewer.key == entry.viewer.key)
            {
                Some(using) => {
                    entry.viewer.clone_from(&using.viewer);
                    entry.on.clone_from(&using.on);
                    entry.ended = None;
                }
                None => {
                    entry.ended.get_or_insert(now);
                }
            }
        }
        for using in uses {
            if !self.shows(&using.viewer.key) {
                self.entries.push(Entry {
                    viewer: using.viewer.clone(),
                    on: using.on.clone(),
                    started: now,
                    ended: None,
                });
            }
        }
    }

    fn name_sites(&mut self, uses: &[Use]) {
        for using in uses.iter().filter(|using| using.viewer.site.is_some()) {
            if self.shows(&using.viewer.key) {
                continue;
            }
            let browser_row = self.entries.iter_mut().find(|entry| {
                entry.ended.is_none()
                    && entry.viewer.site.is_none()
                    && entry.viewer.browser.is_some()
                    && entry.viewer.browser == using.viewer.browser
                    && !uses
                        .iter()
                        .any(|other| other.viewer.key == entry.viewer.key)
            });
            if let Some(entry) = browser_row {
                entry.viewer.clone_from(&using.viewer);
            }
        }
    }

    fn shows(&self, key: &str) -> bool {
        self.entries.iter().any(|entry| entry.viewer.key == key)
    }

    pub fn expire(&mut self, now: Instant) {
        let recent = &mut self.recent;
        self.entries.retain(|entry| match entry.ended {
            Some(ended) if now >= ended.at + HOLD => {
                recent.remember(&entry.viewer, ended, Took::Longer);
                false
            }
            _ => true,
        });
        self.recent.expire(now);
    }

    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.entries
            .iter()
            .filter_map(|entry| entry.ended.map(|ended| ended.at + HOLD))
            .chain(self.recent.next_deadline())
            .min()
    }

    #[must_use]
    pub fn apps(&self) -> Vec<Value> {
        self.entries.iter().map(Entry::to_json).collect()
    }

    #[must_use]
    pub fn apps_with_uses(&self, uses_key: &str) -> Vec<Value> {
        self.entries
            .iter()
            .map(|entry| {
                let mut app = entry.to_json();
                app[uses_key] = json!(entry.on);
                app
            })
            .collect()
    }

    #[must_use]
    pub fn recent(&self) -> Vec<Value> {
        self.recent.view()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::util::browser_sites::Browser;
    use crate::util::viewers::Site;

    fn using(name: &str) -> Use {
        Use {
            viewer: Viewer::named(name.to_string(), None),
            on: vec!["acpi:b".to_string()],
        }
    }

    fn at(start: Instant, seconds: u64) -> Moment {
        Moment {
            at: start + Duration::from_secs(seconds),
            wall: 0.0,
        }
    }

    fn shown(board: &UseBoard) -> Vec<(String, bool)> {
        board
            .apps()
            .iter()
            .map(|app| {
                let name = app["name"].as_str().unwrap().to_string();
                (name, app["live"].as_bool().unwrap())
            })
            .collect()
    }

    #[test]
    fn an_app_that_stops_is_held_then_recent() {
        let start = Instant::now();
        let mut board = UseBoard::default();
        board.update(&[using("Zen"), using("OBS")], at(start, 0));
        board.update(&[using("OBS")], at(start, 5));
        assert_eq!(shown(&board), [("Zen".into(), false), ("OBS".into(), true)]);
        assert_eq!(board.next_deadline(), Some(start + Duration::from_secs(8)));
        board.update(&[using("OBS")], at(start, 7));
        board.expire(start + Duration::from_secs(8));
        assert_eq!(shown(&board), [("OBS".into(), true)]);
        assert_eq!(board.recent()[0]["name"], "Zen");
    }

    #[test]
    fn an_app_back_within_the_hold_goes_on_as_one_use() {
        let start = Instant::now();
        let mut board = UseBoard::default();
        board.update(&[using("Zen")], at(start, 0));
        board.update(&[], at(start, 1));
        board.update(&[using("Zen")], at(start, 2));
        board.expire(start + Duration::from_secs(30));
        assert_eq!(shown(&board), [("Zen".into(), true)]);
        assert_eq!(board.next_deadline(), None);
    }

    fn zen_in(browser: &Browser) -> Viewer {
        Viewer {
            browser: Some(browser.clone()),
            ..Viewer::named("Zen".to_string(), None)
        }
    }

    #[test]
    fn two_copies_of_one_browser_are_one_row_that_names_no_site() {
        let copy = |pid: u32| {
            zen_in(&Browser {
                pid,
                socket: format!("/run/{pid}.sock").into(),
            })
        };
        let mut uses = Vec::new();
        add_use(&mut uses, copy(7), &["mic".to_string()]);
        add_use(&mut uses, copy(7), &["mic".to_string()]);
        assert!(uses[0].viewer.browser.is_some());
        add_use(&mut uses, copy(8), &["usb".to_string()]);
        assert_eq!(uses.len(), 1);
        assert_eq!(uses[0].viewer.browser, None);
        assert_eq!(uses[0].on, ["mic", "usb"]);
    }

    #[test]
    fn a_browser_row_named_late_becomes_its_site_without_ending() {
        let start = Instant::now();
        let browser = Browser {
            pid: 7,
            socket: "/run/7.sock".into(),
        };
        let zen = zen_in(&browser);
        let meet = zen.at_site(&Site {
            name: "meet.example.org".into(),
            tabs: vec!["1".into()],
            icon: None,
        });
        let mut board = UseBoard::default();
        board.update(
            &[Use {
                viewer: zen,
                on: vec![],
            }],
            at(start, 0),
        );
        board.update(
            &[Use {
                viewer: meet,
                on: vec![],
            }],
            at(start, 1),
        );
        board.expire(start + Duration::from_secs(30));
        assert_eq!(board.apps().len(), 1);
        assert_eq!(board.apps()[0]["site"], "meet.example.org");
        assert_eq!(board.apps()[0]["since"], json!(0.0));
        assert!(board.recent().is_empty());
    }

    #[test]
    fn what_each_app_uses_is_listed_only_under_the_key_asked_for() {
        let mut board = UseBoard::default();
        board.update(&[using("Zen")], Moment::now());
        assert_eq!(
            board.apps_with_uses("cameras")[0]["cameras"],
            json!(["acpi:b"])
        );
        assert!(board.apps()[0].get("cameras").is_none());
    }
}
