use std::cell::Cell;
use std::cell::RefCell;
use std::collections::VecDeque;

use super::*;

struct Scripted {
    answers: RefCell<VecDeque<Linked>>,
    classic_up: bool,
    cleared: Cell<u32>,
}

impl Scripted {
    fn new(answers: &[Linked], classic_up: bool) -> Self {
        Self {
            answers: RefCell::new(answers.iter().copied().collect()),
            classic_up,
            cleared: Cell::new(0),
        }
    }
}

impl Dials for Scripted {
    async fn connect(&self) -> zbus::Result<Linked> {
        Ok(self
            .answers
            .borrow_mut()
            .pop_front()
            .unwrap_or(Linked::Busy))
    }

    async fn classic_up(&self) -> bool {
        self.classic_up
    }

    async fn clear(&self) {
        self.cleared.set(self.cleared.get() + 1);
        self.answers.borrow_mut().clear();
        self.answers.borrow_mut().push_back(Linked::Made);
    }
}

#[tokio::test(start_paused = true)]
async fn a_busy_device_is_asked_again_until_it_takes_the_connection() {
    let start = Instant::now();
    let phone = Scripted::new(&[Linked::Busy, Linked::Busy, Linked::Made], false);
    let linked = linked(&phone, start + REACH_LIMIT).await;
    assert_eq!(linked.ok(), Some(Linked::Made));
    assert_eq!(start.elapsed(), 2 * BUSY_RETRY);
    assert_eq!(phone.cleared.get(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_phone_that_missed_the_page_is_paged_again_at_once() {
    let start = Instant::now();
    let phone = Scripted::new(&[Linked::Unanswered, Linked::Made], false);
    let linked = linked(&phone, start + REACH_LIMIT).await;
    assert_eq!(linked.ok(), Some(Linked::Made));
    assert_eq!(start.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn a_device_busy_with_no_classic_link_is_cleared_once_and_connected() {
    let start = Instant::now();
    let phone = Scripted::new(&[], false);
    let linked = linked(&phone, start + REACH_LIMIT).await;
    assert_eq!(linked.ok(), Some(Linked::Made));
    assert_eq!(phone.cleared.get(), 1);
    assert_eq!(start.elapsed(), STUCK_AFTER + CLEAR_SETTLE);
}

#[tokio::test(start_paused = true)]
async fn a_busy_device_is_not_disconnected_when_no_time_is_left_to_connect_after() {
    let start = Instant::now();
    let phone = Scripted::new(&[], false);
    let deadline = start + STUCK_AFTER + CLEAR_SETTLE + Duration::from_secs(1);
    let linked = linked(&phone, deadline).await;
    assert_eq!(linked.ok(), Some(Linked::Busy));
    assert_eq!(phone.cleared.get(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_device_busy_with_its_classic_link_up_is_never_disconnected() {
    let start = Instant::now();
    let phone = Scripted::new(&[], true);
    let linked = linked(&phone, start + REACH_LIMIT).await;
    assert_eq!(linked.ok(), Some(Linked::Busy));
    assert_eq!(phone.cleared.get(), 0);
    assert!(start.elapsed() <= REACH_LIMIT);
}

#[test]
fn a_call_answered_on_the_phone_meanwhile_ends_the_errand_without_a_note() {
    assert!(!Failure::Elsewhere.is_noted());
    for failure in [Failure::Unreachable, Failure::Gone, Failure::OnPhone] {
        assert!(failure.is_noted());
    }
}

#[test]
fn each_failure_has_its_own_words() {
    let notes = [
        Failure::Unreachable.note(),
        Failure::SoundStayed.note(),
        Failure::Gone.note(),
        Failure::OnPhone.note(),
        Failure::Elsewhere.note(),
    ];
    assert_eq!(
        notes.iter().collect::<std::collections::HashSet<_>>().len(),
        5
    );
}
