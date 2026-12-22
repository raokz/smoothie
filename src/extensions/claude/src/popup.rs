use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;

use serde_json::Value;
use serde_json::json;
use smoothie_ext::Answer;

use super::jump;
use super::jump::InView;
use super::session::Session;
use super::session::Status;

const ASKING_PHRASES: [&str; 2] = ["Claude needs your permission", "Claude needs your input"];
const TERMINAL_APPS: [&str; 2] = ["kitty", "ghostty"];
const VSCODE_APP_NAMES: [&str; 2] = ["vscode", "visual studio code"];
const VSCODE_APP_IDS: [&str; 3] = ["code", "code-oss", "code-insiders"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Incoming {
    app: String,
    app_id: String,
    summary: String,
    body: String,
}

impl Incoming {
    #[must_use]
    pub(super) fn of(event: &Value) -> Incoming {
        let text = |key: &str| {
            event
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        Incoming {
            app: text("app"),
            app_id: text("app_id"),
            summary: text("summary"),
            body: text("body"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Spell {
    id: String,
    since_bits: u64,
}

impl Spell {
    #[must_use]
    pub(super) fn of(session: &Session) -> Spell {
        Spell {
            id: session.id.clone(),
            since_bits: session.since.to_bits(),
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct KnownKinds(Arc<Mutex<Vec<bool>>>);

impl KnownKinds {
    #[must_use]
    pub(super) fn answer_to(&self, note: &Incoming) -> Answer {
        let known_kinds = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match already_known(note, &known_kinds) {
            Some(true) => Answer::Cancel,
            Some(false) => Answer::Pass,
            None => Answer::Wait,
        }
    }

    fn set(&self, kinds: Vec<bool>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = kinds;
    }
}

#[derive(Default)]
pub(super) struct Popup {
    primed: bool,
    dealt_with: HashSet<Spell>,
    on_card: HashSet<Spell>,
    known_to_you: HashSet<Spell>,
    known_kinds: KnownKinds,
    arrivals: u64,
}

fn asking(list: &[Session]) -> impl Iterator<Item = &Session> {
    list.iter().filter(|s| s.status == Status::Waiting)
}

impl Popup {
    #[must_use]
    pub(super) fn unnoticed<'a>(&self, list: &'a [Session]) -> Vec<&'a Session> {
        if !self.primed {
            return Vec::new();
        }
        asking(list)
            .filter(|s| !self.dealt_with.contains(&Spell::of(s)))
            .collect()
    }

    pub(super) fn notice(
        &mut self,
        list: &[Session],
        views: &HashMap<Spell, InView>,
        panel_open: bool,
    ) {
        let live: HashSet<Spell> = asking(list).map(Spell::of).collect();
        self.dealt_with.retain(|spell| live.contains(spell));
        self.on_card.retain(|spell| live.contains(spell));
        self.known_to_you.retain(|spell| live.contains(spell));
        let mut arrived = false;
        for spell in asking(list).map(Spell::of) {
            if !self.dealt_with.insert(spell.clone()) || !self.primed {
                continue;
            }
            let view = if panel_open {
                InView::Looking
            } else {
                views.get(&spell).copied().unwrap_or(InView::Elsewhere)
            };
            match view {
                InView::Looking => {
                    self.known_to_you.insert(spell);
                }
                InView::Fullscreen => {}
                InView::Elsewhere => {
                    self.on_card.insert(spell.clone());
                    self.known_to_you.insert(spell);
                    arrived = true;
                }
            }
        }
        self.primed = true;
        self.arrivals += u64::from(arrived);
        self.share_known_kinds(list);
    }

    pub(super) fn later(&mut self) {
        self.on_card.clear();
    }

    pub(super) fn went_to(&mut self, session: &Session) {
        self.on_card.remove(&Spell::of(session));
    }

    #[must_use]
    pub(super) fn topic(&self, list: &[Session]) -> Value {
        let rows: Vec<&str> = asking(list)
            .filter(|s| self.on_card.contains(&Spell::of(s)))
            .map(|s| s.id.as_str())
            .collect();
        let summary = match rows.len() {
            0 => String::new(),
            1 => "Needs you".into(),
            n => format!("{n} sessions need you"),
        };
        json!({"rows": rows, "summary": summary, "seq": self.arrivals})
    }

    #[must_use]
    pub(super) fn known_kinds(&self) -> KnownKinds {
        self.known_kinds.clone()
    }

    #[cfg(test)]
    fn answer_to(&self, note: &Incoming) -> Answer {
        self.known_kinds.answer_to(note)
    }

    fn share_known_kinds(&self, list: &[Session]) {
        self.known_kinds.set(
            asking(list)
                .filter(|s| self.known_to_you.contains(&Spell::of(s)))
                .map(Session::in_vscode)
                .collect(),
        );
    }
}

pub(super) fn views_of(
    asking: &[(Session, String)],
    active: &Value,
    clients: &Value,
    home: &str,
) -> HashMap<Spell, InView> {
    asking
        .iter()
        .map(|(session, title)| {
            let view = jump::in_view(session, title, active, clients, home);
            (Spell::of(session), view)
        })
        .collect()
}

fn sent_from_vscode(note: &Incoming) -> Option<bool> {
    let sender = format!("{} {}", note.app_id, note.app).to_lowercase();
    if TERMINAL_APPS.iter().any(|name| sender.contains(name)) {
        return Some(false);
    }
    let vscode = VSCODE_APP_NAMES.iter().any(|name| sender.contains(name))
        || VSCODE_APP_IDS.contains(&note.app_id.to_lowercase().as_str());
    vscode.then_some(true)
}

fn already_known(note: &Incoming, known_kinds: &[bool]) -> Option<bool> {
    let Some(from_vscode) = sent_from_vscode(note) else {
        return Some(false);
    };
    let text = format!("{} {}", note.summary, note.body);
    if !ASKING_PHRASES.iter().any(|phrase| text.contains(phrase)) {
        return Some(false);
    }
    known_kinds.contains(&from_vscode).then_some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str, status: &str, since_ms: u64, entrypoint: &str) -> Session {
        Session::parse(&json!({
            "pid": 1,
            "sessionId": id,
            "status": status,
            "statusUpdatedAt": since_ms,
            "entrypoint": entrypoint,
        }))
        .expect("a session file with a pid")
    }

    fn asks(id: &str, since_ms: u64) -> Session {
        session(id, "waiting", since_ms, "cli")
    }

    fn notice(popup: &mut Popup, list: &[Session], view: InView) {
        let views = list.iter().map(|s| (Spell::of(s), view)).collect();
        popup.notice(list, &views, false);
    }

    fn rows(popup: &Popup, list: &[Session]) -> Value {
        popup.topic(list)["rows"].clone()
    }

    fn note(app: &str, summary: &str) -> Incoming {
        Incoming::of(&json!({
            "id": 1,
            "again": false,
            "app": app,
            "app_id": app.to_lowercase(),
            "summary": summary,
            "body": "",
        }))
    }

    #[test]
    fn asks_already_waiting_at_start_are_left_to_the_bar() {
        let mut popup = Popup::default();
        let list = [asks("a", 1000)];
        notice(&mut popup, &list, InView::Elsewhere);
        assert_eq!(rows(&popup, &list), json!([]));
    }

    #[test]
    fn a_new_ask_comes_up_once_and_goes_when_answered() {
        let mut popup = Popup::default();
        notice(&mut popup, &[], InView::Elsewhere);
        let list = [asks("a", 1000)];
        notice(&mut popup, &list, InView::Elsewhere);
        assert_eq!(rows(&popup, &list), json!(["a"]));
        assert_eq!(popup.topic(&list)["summary"], "Needs you");
        assert_eq!(popup.topic(&list)["seq"], 1);
        popup.later();
        notice(&mut popup, &list, InView::Elsewhere);
        assert_eq!(rows(&popup, &list), json!([]));
        let answered = [session("a", "busy", 2000, "cli")];
        notice(&mut popup, &answered, InView::Elsewhere);
        let asks_again = [asks("a", 3000)];
        notice(&mut popup, &asks_again, InView::Elsewhere);
        assert_eq!(rows(&popup, &asks_again), json!(["a"]));
    }

    #[test]
    fn nothing_comes_up_for_a_chat_in_front_of_you_or_over_fullscreen() {
        for view in [InView::Looking, InView::Fullscreen] {
            let mut popup = Popup::default();
            notice(&mut popup, &[], InView::Elsewhere);
            let list = [asks("a", 1000)];
            notice(&mut popup, &list, view);
            assert_eq!(rows(&popup, &list), json!([]));
        }
    }

    #[test]
    fn the_notification_goes_only_when_the_ask_is_known_to_you() {
        let mut popup = Popup::default();
        let asking = note("kitty", "Claude needs your permission to use Bash");
        notice(&mut popup, &[], InView::Elsewhere);
        assert_eq!(popup.answer_to(&asking), Answer::Wait);
        notice(&mut popup, &[asks("a", 1000)], InView::Elsewhere);
        assert_eq!(popup.answer_to(&asking), Answer::Cancel);
        assert_eq!(
            popup.answer_to(&note("kitty", "Claude is waiting for your input")),
            Answer::Pass
        );
        assert_eq!(
            popup.answer_to(&note("Code", "Claude needs your permission")),
            Answer::Wait
        );
        assert_eq!(
            popup.answer_to(&note("Firefox", "Claude needs your permission")),
            Answer::Pass
        );
        notice(&mut popup, &[], InView::Elsewhere);
        assert_eq!(popup.answer_to(&asking), Answer::Wait);
    }
}
