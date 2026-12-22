use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value as Variant;

use super::errand::Errand;

const LONGEST_KEY: usize = 512;
const LONGEST_NAME: usize = 300;
const LONGEST_NUMBER: usize = 64;
const LONGEST_STATUS: usize = 80;
const UNKNOWN_CALLER: &str = "Unknown";
pub(super) const ANSWER: &str = "answer";
const DECLINE: &str = "decline";
const HANG_UP: &str = "hang_up";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Ringing,
    Active,
}

impl Phase {
    fn read(word: &str) -> Option<Self> {
        match word {
            "ringing" => Some(Self::Ringing),
            "active" => Some(Self::Active),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Ringing => "ringing",
            Self::Active => "active",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Own {
    pub(super) answer: bool,
    pub(super) here: Option<Mic>,
    pub(super) errand: Option<Errand>,
    pub(super) ends: bool,
}

impl Own {
    pub(super) fn answering(self) -> bool {
        self.errand == Some(Errand::Answer)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mic {
    Live,
    Muted,
}

impl Mic {
    pub(super) fn of(muted: bool) -> Self {
        if muted { Self::Muted } else { Self::Live }
    }
}

#[derive(Deserialize)]
struct Told {
    key: String,
    state: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    number: Option<String>,
    #[serde(default)]
    video: bool,
    #[serde(default)]
    hands_free: bool,
    #[serde(default)]
    since: Option<u64>,
    #[serde(default)]
    can: Vec<String>,
    #[serde(default)]
    status: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct DeviceCall {
    pub(super) key: String,
    pub(super) phase: Phase,
    pub(super) name: String,
    pub(super) number: String,
    pub(super) video: bool,
    pub(super) hands_free: bool,
    pub(super) since_s: i64,
    since_told: bool,
    can: Vec<String>,
    status: String,
    pub(super) note: Option<&'static str>,
}

impl DeviceCall {
    pub(super) fn read(body: &Value, now_s: i64) -> Option<Self> {
        let told = Told::deserialize(body).ok()?;
        if told.key.is_empty() || told.key.len() > LONGEST_KEY {
            return None;
        }
        let phase = Phase::read(&told.state)?;
        let number = clipped(&told.number.unwrap_or_default(), LONGEST_NUMBER);
        let mut name = clipped(&told.name, LONGEST_NAME);
        if name.is_empty() {
            name = if number.is_empty() {
                UNKNOWN_CALLER.to_owned()
            } else {
                number.clone()
            };
        }
        let since_s = told
            .since
            .and_then(|ms| i64::try_from(ms / 1000).ok())
            .unwrap_or(now_s);
        Some(Self {
            key: told.key,
            phase,
            name,
            number,
            video: told.video,
            hands_free: told.hands_free,
            since_s,
            since_told: told.since.is_some(),
            can: told.can,
            status: clipped(&told.status, LONGEST_STATUS),
            note: None,
        })
    }

    pub(super) fn keeping_clock_of(mut self, before: Option<&Self>) -> Self {
        if let Some(before) = before
            && before.key == self.key
            && before.phase == Phase::Active
            && self.phase == Phase::Active
            && !self.since_told
        {
            self.since_s = before.since_s;
        }
        self
    }

    pub(super) fn can(&self, what: &str) -> bool {
        self.can.iter().any(|can| can == what)
    }

    pub(super) fn answered(&self, now_s: i64) -> Self {
        Self {
            phase: Phase::Active,
            since_s: now_s,
            since_told: false,
            status: String::new(),
            note: None,
            ..self.clone()
        }
    }

    pub(super) fn take_caller(&mut self, told: &Self) {
        self.name.clone_from(&told.name);
        self.number.clone_from(&told.number);
        self.video = told.video;
    }

    pub(super) fn answer_shows(&self, hands_free_ready: bool) -> bool {
        self.phase == Phase::Ringing && self.hands_free && hands_free_ready
    }

    pub(super) fn ends_hands_free(&self, hands_free_ready: bool) -> bool {
        self.hands_free && hands_free_ready
    }

    pub(super) fn hang_up_press(&self) -> &'static str {
        match self.phase {
            Phase::Ringing => DECLINE,
            Phase::Active => HANG_UP,
        }
    }

    pub(super) fn dict(&self, own: Own) -> HashMap<String, OwnedValue> {
        let ringing = self.phase == Phase::Ringing;
        let mut fields: Vec<(&str, Variant)> = vec![
            ("id", self.key.clone().into()),
            ("state", self.phase.word().into()),
            ("name", self.name.clone().into()),
            ("line", self.number.clone().into()),
            ("since", self.since_s.into()),
            ("video", self.video.into()),
            ("phone", true.into()),
            ("answer", own.answer.into()),
            ("here", own.here.is_some().into()),
            ("muted", (own.here == Some(Mic::Muted)).into()),
            ("taking", own.answering().into()),
            ("ending", (own.errand == Some(Errand::End)).into()),
            (
                "decline",
                (ringing && (own.ends || self.can(DECLINE) || self.can(HANG_UP))).into(),
            ),
            (
                "hang_up",
                (!ringing && (own.here.is_some() || own.ends || self.can(HANG_UP))).into(),
            ),
        ];
        if !ringing && own.here.is_none() && !self.status.is_empty() {
            fields.push(("status", self.status.clone().into()));
        }
        if let Some(note) = self.note {
            fields.push(("note", note.into()));
        }
        fields
            .into_iter()
            .filter_map(|(key, value)| Some((key.to_owned(), value.try_into_owned().ok()?)))
            .collect()
    }
}

fn clipped(text: &str, most_chars: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(most_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn told() -> Value {
        json!({
            "key": "0|com.example.incall|1",
            "state": "ringing",
            "name": "Alice",
            "number": "+15550100",
            "video": false,
            "hands_free": true,
            "can": ["answer", "decline"],
        })
    }

    #[test]
    fn a_ringing_call_reads() {
        let call = DeviceCall::read(&told(), 100).unwrap();
        assert_eq!(call.phase, Phase::Ringing);
        assert_eq!(call.name, "Alice");
        assert_eq!(call.number, "+15550100");
        assert_eq!(call.since_s, 100);
        assert_eq!(call.hang_up_press(), "decline");
    }

    #[test]
    fn bad_calls_are_dropped_and_long_words_cut() {
        let mut body = told();
        body["state"] = json!("calling");
        assert!(DeviceCall::read(&body, 0).is_none());
        let mut body = told();
        body["key"] = json!("");
        assert!(DeviceCall::read(&body, 0).is_none());
        let mut body = told();
        body["name"] = json!("n".repeat(900));
        body["number"] = json!("1".repeat(200));
        let call = DeviceCall::read(&body, 0).unwrap();
        assert_eq!(call.name.chars().count(), LONGEST_NAME);
        assert_eq!(call.number.chars().count(), LONGEST_NUMBER);
        assert!(DeviceCall::read(&json!({"key": 5, "state": "active"}), 0).is_none());
    }

    #[test]
    fn a_call_without_a_name_is_called_by_its_number_or_unknown() {
        let call = DeviceCall::read(&json!({"key": "k", "state": "active", "number": "123"}), 0);
        assert_eq!(call.unwrap().name, "123");
        let call = DeviceCall::read(&json!({"key": "k", "state": "active"}), 0);
        assert_eq!(call.unwrap().name, UNKNOWN_CALLER);
    }

    #[test]
    fn a_ringing_call_that_only_hangs_up_shows_decline_and_no_answer_of_its_own() {
        let mut body = told();
        body["can"] = json!(["hang_up"]);
        let call = DeviceCall::read(&body, 0).unwrap();
        assert_eq!(call.hang_up_press(), "decline");
        let dict = call.dict(Own::default());
        assert!(!bool::try_from(dict["answer"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(dict["decline"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(dict["hang_up"].try_clone().unwrap()).unwrap());
    }

    #[test]
    fn an_active_call_hangs_up() {
        let body = json!({"key": "k", "state": "active", "can": ["hang_up"], "video": true});
        let call = DeviceCall::read(&body, 0).unwrap();
        assert_eq!(call.hang_up_press(), "hang_up");
        let dict = call.dict(Own::default());
        assert!(bool::try_from(dict["hang_up"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(dict["decline"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(dict["video"].try_clone().unwrap()).unwrap());
    }

    #[test]
    fn the_phones_own_words_for_an_active_call_show_until_it_is_here() {
        let body = json!({"key": "k", "state": "active", "status": "Direct voicemail\n"});
        let call = DeviceCall::read(&body, 0).unwrap();
        let dict = call.dict(Own::default());
        assert_eq!(
            String::try_from(dict["status"].try_clone().unwrap()).unwrap(),
            "Direct voicemail"
        );
        let here = Own {
            here: Some(Mic::Live),
            ..Own::default()
        };
        assert!(!call.dict(here).contains_key("status"));
        assert!(!call.answered(5).dict(Own::default()).contains_key("status"));
        let mut ringing = told();
        ringing["status"] = json!("Incoming call");
        let dict = DeviceCall::read(&ringing, 0).unwrap().dict(Own::default());
        assert!(!dict.contains_key("status"));
    }

    #[test]
    fn the_dict_carries_what_the_card_reads() {
        let own = Own {
            answer: true,
            ..Own::default()
        };
        let dict = DeviceCall::read(&told(), 100).unwrap().dict(own);
        assert_eq!(
            String::try_from(dict["id"].try_clone().unwrap()).unwrap(),
            "0|com.example.incall|1"
        );
        assert_eq!(
            String::try_from(dict["state"].try_clone().unwrap()).unwrap(),
            "ringing"
        );
        assert_eq!(
            String::try_from(dict["line"].try_clone().unwrap()).unwrap(),
            "+15550100"
        );
        assert_eq!(
            i64::try_from(dict["since"].try_clone().unwrap()).unwrap(),
            100
        );
        assert!(bool::try_from(dict["phone"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(dict["video"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(dict["answer"].try_clone().unwrap()).unwrap());
    }

    #[test]
    fn an_answered_call_is_active_from_now_and_keeps_who_called() {
        let call = DeviceCall::read(&told(), 5).unwrap().answered(90);
        assert_eq!(call.phase, Phase::Active);
        assert_eq!(call.since_s, 90);
        assert_eq!(call.name, "Alice");
        assert_eq!(call.key, "0|com.example.incall|1");
    }

    #[test]
    fn a_call_here_takes_the_caller_the_phone_names_later() {
        let unnamed = json!({"key": "k", "state": "ringing", "name": "Call"});
        let mut here = DeviceCall::read(&unnamed, 5).unwrap().answered(90);
        here.take_caller(&DeviceCall::read(&told(), 6).unwrap());
        assert_eq!(here.name, "Alice");
        assert_eq!(here.number, "+15550100");
        assert_eq!(here.phase, Phase::Active);
        assert_eq!(here.since_s, 90);
    }

    #[test]
    fn answer_shows_only_for_a_ringing_call_whose_phone_can_take_hands_free() {
        let ringing = DeviceCall::read(&told(), 0).unwrap();
        assert!(ringing.answer_shows(true));
        assert!(!ringing.answer_shows(false));
        let active = json!({"key": "k", "state": "active", "can": ["hang_up"]});
        assert!(!DeviceCall::read(&active, 0).unwrap().answer_shows(true));
        let mut aside = told();
        aside.as_object_mut().unwrap().remove("hands_free");
        assert!(!DeviceCall::read(&aside, 0).unwrap().answer_shows(true));
    }

    #[test]
    fn a_call_here_carries_here_and_muted_and_can_always_hang_up() {
        let active = json!({"key": "k", "state": "active"});
        let call = DeviceCall::read(&active, 0).unwrap();
        let there = call.dict(Own::default());
        assert!(!bool::try_from(there["hang_up"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(there["here"].try_clone().unwrap()).unwrap());
        let own = Own {
            here: Some(Mic::Muted),
            ..Own::default()
        };
        let here = call.dict(own);
        assert!(bool::try_from(here["hang_up"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(here["here"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(here["muted"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(here["answer"].try_clone().unwrap()).unwrap());
    }
}
