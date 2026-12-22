use serde_json::{Value, json};
use smoothie_ext::Answer;

use super::note::Note;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    ShownElsewhere,
    NotShown,
    Maybe,
}

impl Verdict {
    #[must_use]
    pub(super) fn of_hook(answer: Answer) -> Verdict {
        match answer {
            Answer::Cancel => Verdict::ShownElsewhere,
            Answer::Wait => Verdict::Maybe,
            Answer::Pass => Verdict::NotShown,
        }
    }
}

#[must_use]
pub(super) fn hook_event(note: &Note, again: bool) -> Value {
    json!({
        "id": note.id,
        "again": again,
        "app": note.app,
        "app_id": note.app_id,
        "summary": note.summary,
        "body": note.body_as_sent,
    })
}

#[cfg(test)]
mod tests {
    use smoothie_ext::Answer;

    use super::Verdict;

    #[test]
    fn a_hooks_cancel_is_shown_elsewhere_and_a_wait_a_maybe() {
        for (answer, decided) in [
            (Answer::Cancel, Verdict::ShownElsewhere),
            (Answer::Wait, Verdict::Maybe),
            (Answer::Pass, Verdict::NotShown),
        ] {
            assert_eq!(Verdict::of_hook(answer), decided, "{answer:?}");
        }
    }
}
