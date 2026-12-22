use std::collections::VecDeque;

use serde_json::Value;
use tokio::sync::mpsc;
use tokio::task::{JoinError, JoinHandle};

use super::center::Asking;
use super::note::Note;
use super::quiet::Verdict;
use crate::hooks::{Hooks, NOTIFY_INCOMING};

pub(super) struct Hooked {
    pub(super) note: Note,
    pub(super) asking: Asking,
    pub(super) verdict: Verdict,
    pub(super) event: Value,
}

pub(super) async fn ask_hooks(
    hooks: Hooks,
    mut asked: mpsc::UnboundedReceiver<Hooked>,
    answered: mpsc::UnboundedSender<Hooked>,
) {
    let mut asking: VecDeque<JoinHandle<Hooked>> = VecDeque::new();
    loop {
        tokio::select! {
            next = asked.recv() => match next {
                Some(hooked) => asking.push_back(tokio::spawn(ask(hooks.clone(), hooked))),
                None => return,
            },
            first = first_answered(&mut asking) => {
                asking.pop_front();
                if let Ok(hooked) = first
                    && answered.send(hooked).is_err()
                {
                    return;
                }
            }
        }
    }
}

async fn first_answered(asking: &mut VecDeque<JoinHandle<Hooked>>) -> Result<Hooked, JoinError> {
    match asking.front_mut() {
        Some(first) => first.await,
        None => std::future::pending().await,
    }
}

async fn ask(hooks: Hooks, mut hooked: Hooked) -> Hooked {
    let answer = hooks.ask(&NOTIFY_INCOMING, &hooked.event).await;
    hooked.verdict = Verdict::of_hook(answer);
    hooked
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;
    use smoothie_ext::Answer;
    use tokio::sync::mpsc;

    use super::super::tests::note;
    use super::*;
    use crate::hooks::Asked;

    #[tokio::test]
    async fn hooked_notes_are_asked_side_by_side_and_handed_back_in_order() {
        let hooks = Hooks::default();
        let (asks, mut heard) = mpsc::unbounded_channel::<Asked>();
        let apps = BTreeMap::from([("apps".to_string(), vec!["code".to_string()])]);
        hooks.hook(
            "probe",
            &BTreeMap::from([(NOTIFY_INCOMING.name.to_string(), apps)]),
            &asks,
        );
        let (to_ask, asked) = mpsc::unbounded_channel();
        let (answered, mut handed_back) = mpsc::unbounded_channel();
        tokio::spawn(ask_hooks(hooks, asked, answered));
        for id in [1, 2] {
            let hooked = Hooked {
                note: note(id, 1),
                asking: Asking::First,
                verdict: Verdict::NotShown,
                event: json!({"app": "code", "app_id": ""}),
            };
            to_ask.send(hooked).expect("asked");
        }
        let first = heard.recv().await.expect("the first ask");
        let second = heard
            .recv()
            .await
            .expect("the second, before the first is answered");
        second.answer.send(Answer::Cancel).expect("answered");
        first.answer.send(Answer::Pass).expect("answered");
        for (id, verdict) in [(1, Verdict::NotShown), (2, Verdict::ShownElsewhere)] {
            let back = handed_back.recv().await.expect("handed back");
            assert_eq!((back.note.id, back.verdict), (id, verdict));
        }
    }
}
