use std::collections::HashMap;
use std::time::Duration;

use tokio::time;
use tokio::time::Instant;

const ANSWER_LIMIT: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Press {
    pub(crate) device: String,
    pub(crate) key: String,
    pub(crate) action: String,
}

impl Press {
    fn of(device: &str, key: &str, action: &str) -> Self {
        Self {
            device: device.to_owned(),
            key: key.to_owned(),
            action: action.to_owned(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Presses {
    unanswered: HashMap<Press, Instant>,
}

impl Presses {
    pub(crate) fn sent(&mut self, device: &str, key: &str, action: &str) {
        self.unanswered.insert(
            Press::of(device, key, action),
            Instant::now() + ANSWER_LIMIT,
        );
    }

    pub(crate) fn answered(&mut self, device: &str, key: &str, action: &str) -> bool {
        self.unanswered
            .remove(&Press::of(device, key, action))
            .is_some_and(|due| due > Instant::now())
    }

    pub(crate) async fn next_overdue(&mut self) -> Press {
        let next = self
            .unanswered
            .iter()
            .min_by_key(|(_, due)| **due)
            .map(|(press, due)| (press.clone(), *due));
        let Some((press, due)) = next else {
            return std::future::pending().await;
        };
        time::sleep_until(due).await;
        self.unanswered.remove(&press);
        press
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_press_is_answered_once_and_only_in_time() {
        let mut presses = Presses::default();
        assert!(!presses.answered("tablet", "note", "1"));
        presses.sent("tablet", "note", "1");
        assert!(!presses.answered("phone", "note", "1"));
        assert!(!presses.answered("tablet", "note", "2"));
        assert!(presses.answered("tablet", "note", "1"));
        assert!(!presses.answered("tablet", "note", "1"));
        presses.sent("tablet", "note", "1");
        time::advance(ANSWER_LIMIT).await;
        assert!(!presses.answered("tablet", "note", "1"));
    }

    #[tokio::test(start_paused = true)]
    async fn only_a_press_left_unanswered_comes_due() {
        let mut presses = Presses::default();
        presses.sent("tablet", "answered", "1");
        presses.sent("tablet", "lost", "1");
        assert!(presses.answered("tablet", "answered", "1"));
        assert_eq!(
            presses.next_overdue().await,
            Press::of("tablet", "lost", "1")
        );
        let quiet = time::timeout(ANSWER_LIMIT * 2, presses.next_overdue()).await;
        assert!(quiet.is_err());
    }
}
