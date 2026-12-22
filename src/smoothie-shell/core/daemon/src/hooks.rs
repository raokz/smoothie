use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::Value;
use smoothie_ext::Answer;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinSet;
use tokio::time;

const ANSWER_WITHIN: Duration = Duration::from_millis(200);

pub struct HookPoint {
    pub name: &'static str,
    pub narrowed_by: &'static [&'static str],
    wants: fn(&Narrowing, &Value) -> bool,
}

const APPS: &str = "apps";

pub const NOTIFY_INCOMING: HookPoint = HookPoint {
    name: "notify.incoming",
    narrowed_by: &[APPS],
    wants: names_its_app,
};

pub const HOOK_POINTS: &[HookPoint] = &[NOTIFY_INCOMING];

pub type Narrowing = BTreeMap<String, Vec<String>>;

fn names_its_app(narrowing: &Narrowing, event: &Value) -> bool {
    let from = [&event["app"], &event["app_id"]]
        .into_iter()
        .filter_map(Value::as_str)
        .filter(|name| !name.is_empty());
    let named = narrowing.get(APPS).into_iter().flatten();
    from.into_iter()
        .any(|app| named.clone().any(|named| named.eq_ignore_ascii_case(app)))
}

pub struct Asked {
    pub hook: &'static str,
    pub event: Value,
    pub answer: oneshot::Sender<Answer>,
}

struct Hooked {
    owner: String,
    hook: String,
    narrowing: Narrowing,
    asks: mpsc::UnboundedSender<Asked>,
}

impl Hooked {
    fn wants(&self, point: &HookPoint, event: &Value) -> bool {
        self.hook == point.name && (point.wants)(&self.narrowing, event)
    }
}

#[derive(Clone, Default)]
pub struct Hooks(Arc<Mutex<Vec<Hooked>>>);

impl Hooks {
    fn hooked(&self) -> MutexGuard<'_, Vec<Hooked>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn hook(
        &self,
        owner: &str,
        hooks: &BTreeMap<String, Narrowing>,
        asks: &mpsc::UnboundedSender<Asked>,
    ) {
        let mut hooked = self.hooked();
        hooked.retain(|each| each.owner != owner);
        hooked.extend(hooks.iter().map(|(hook, narrowing)| Hooked {
            owner: owner.to_string(),
            hook: hook.clone(),
            narrowing: narrowing.clone(),
            asks: asks.clone(),
        }));
    }

    pub fn unhook(&self, owner: &str) {
        self.hooked().retain(|each| each.owner != owner);
    }

    #[must_use]
    pub fn wanted(&self, point: &HookPoint, event: &Value) -> bool {
        self.hooked()
            .iter()
            .any(|hooked| hooked.wants(point, event))
    }

    pub async fn ask(&self, point: &HookPoint, event: &Value) -> Answer {
        let mut answers = JoinSet::new();
        for hooked in self.hooked().iter() {
            if !hooked.wants(point, event) {
                continue;
            }
            let (answer, answered) = oneshot::channel();
            let sent = hooked.asks.send(Asked {
                hook: point.name,
                event: event.clone(),
                answer,
            });
            if sent.is_ok() {
                answers.spawn(time::timeout(ANSWER_WITHIN, answered));
            }
        }
        let mut answer = Answer::Pass;
        while let Some(joined) = answers.join_next().await {
            match joined {
                Ok(Ok(Ok(Answer::Cancel))) => return Answer::Cancel,
                Ok(Ok(Ok(Answer::Wait))) => answer = Answer::Wait,
                _ => {}
            }
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn apps(names: &[&str]) -> BTreeMap<String, Narrowing> {
        let narrowing = Narrowing::from([(
            "apps".to_string(),
            names.iter().map(ToString::to_string).collect(),
        )]);
        BTreeMap::from([(NOTIFY_INCOMING.name.to_string(), narrowing)])
    }

    fn answering(answer: Answer) -> mpsc::UnboundedSender<Asked> {
        let (asks, mut asked) = mpsc::unbounded_channel::<Asked>();
        tokio::spawn(async move {
            while let Some(asked) = asked.recv().await {
                asked.answer.send(answer).ok();
            }
        });
        asks
    }

    fn from_code() -> Value {
        json!({"app": "Code", "app_id": ""})
    }

    #[tokio::test]
    async fn one_cancel_cancels_and_a_wait_outweighs_a_pass() {
        let hooks = Hooks::default();
        hooks.hook("a", &apps(&["code"]), &answering(Answer::Pass));
        hooks.hook("b", &apps(&["code"]), &answering(Answer::Wait));
        assert_eq!(
            hooks.ask(&NOTIFY_INCOMING, &from_code()).await,
            Answer::Wait
        );
        hooks.hook("c", &apps(&["code"]), &answering(Answer::Cancel));
        assert_eq!(
            hooks.ask(&NOTIFY_INCOMING, &from_code()).await,
            Answer::Cancel
        );
    }

    #[tokio::test]
    async fn only_hooks_whose_narrowing_wants_the_event_are_asked() {
        let hooks = Hooks::default();
        hooks.hook("a", &apps(&["ghostty"]), &answering(Answer::Cancel));
        assert_eq!(
            hooks.ask(&NOTIFY_INCOMING, &from_code()).await,
            Answer::Pass
        );
    }

    #[test]
    fn notify_incoming_is_narrowed_to_an_app_by_its_name_or_id_in_any_case() {
        let narrowing = &apps(&["code"])[NOTIFY_INCOMING.name];
        let wants = |event: Value| (NOTIFY_INCOMING.wants)(narrowing, &event);
        assert!(wants(json!({"app": "Code", "app_id": ""})));
        assert!(wants(json!({"app": "", "app_id": "code"})));
        assert!(!wants(json!({"app": "ghostty", "app_id": ""})));
        let empty = Narrowing::from([(APPS.to_string(), vec![String::new()])]);
        assert!(!(NOTIFY_INCOMING.wants)(
            &empty,
            &json!({"app": "", "app_id": ""})
        ));
    }

    #[tokio::test]
    async fn a_hook_that_doesnt_answer_in_time_passes() {
        let hooks = Hooks::default();
        let (asks, _kept_unanswered) = mpsc::unbounded_channel();
        hooks.hook("a", &apps(&["code"]), &asks);
        assert_eq!(
            hooks.ask(&NOTIFY_INCOMING, &from_code()).await,
            Answer::Pass
        );
    }

    #[tokio::test]
    async fn an_unhooked_owner_is_asked_nothing() {
        let hooks = Hooks::default();
        hooks.hook("a", &apps(&["code"]), &answering(Answer::Cancel));
        hooks.unhook("a");
        assert_eq!(
            hooks.ask(&NOTIFY_INCOMING, &from_code()).await,
            Answer::Pass
        );
    }
}
