use super::*;

fn mark(id: i32) -> Mark {
    Mark {
        id,
        ts: i64::from(id),
    }
}

fn whole(id: i32) -> Reach {
    Reach {
        whole: Some(mark(id)),
        earlier: None,
    }
}

#[test]
fn a_chat_never_paged_is_whole_from_its_newest_message() {
    let reach = Reach::default().newest_is(mark(900), Some(900));
    assert_eq!(reach, whole(900));
    assert_eq!(reach.page_to(mark(850)), whole(850));
}

#[test]
fn nothing_new_keeps_what_was_reached() {
    assert_eq!(whole(400).newest_is(mark(900), Some(900)), whole(400));
    assert_eq!(whole(400).newest_is(mark(890), Some(900)), whole(400));
}

#[test]
fn messages_missed_while_away_join_the_older_ones_once_the_pages_meet() {
    let away = whole(400).newest_is(mark(1000), Some(900));
    assert_eq!(away.whole, Some(mark(1000)));
    let halfway = away.page_to(mark(950));
    assert_eq!(halfway.whole, Some(mark(950)));
    assert_eq!(halfway.page_to(mark(899)), whole(400));
}

#[test]
fn a_page_of_newest_messages_never_raises_the_reach() {
    assert_eq!(whole(400).page_to(mark(850)), whole(400));
}

#[test]
fn a_newest_page_that_misses_the_held_messages_leaves_a_gap_to_fill() {
    let away = whole(400).newest_page_to(mark(951), Some(900));
    assert_eq!(away.whole, Some(mark(951)));
    assert_eq!(away.newest_is(mark(1000), Some(1000)), away);
    assert_eq!(away.page_to(mark(890)), whole(400));
    let meeting = whole(400).newest_page_to(mark(880), Some(900));
    assert_eq!(meeting, whole(400));
}

#[test]
fn a_second_look_at_one_gap_keeps_the_older_stretch() {
    let away = whole(400).newest_is(mark(1000), Some(900));
    let again = away.newest_page_to(mark(1020), Some(900));
    assert_eq!(again.whole, Some(mark(1020)));
    assert_eq!(again.page_to(mark(900)), whole(400));
    let overlapping = away.newest_page_to(mark(960), Some(900));
    assert_eq!(overlapping.whole, Some(mark(960)));
    assert_eq!(overlapping.page_to(mark(900)), whole(400));
}

#[test]
fn a_page_that_starts_right_after_the_held_messages_leaves_no_gap() {
    assert_eq!(whole(400).newest_page_to(mark(901), Some(900)), whole(400));
}

#[test]
fn only_a_skipped_number_is_a_gap() {
    assert!(!skips(900, 901));
    assert!(!skips(900, 900));
    assert!(!skips(900, 850));
    assert!(skips(900, 902));
}

#[test]
fn a_topic_shows_its_own_older_pages_but_not_a_stray_pin() {
    let row = |id: i32, topic: u32| Shown {
        id: id.to_string(),
        ts: i64::from(id),
        topic,
        ..Shown::default()
    };
    let shown = |m: &Shown| in_reach(m, Some(mark(900)), 7, Some(500));
    assert!(shown(&row(950, 3)));
    assert!(shown(&row(600, 7)));
    assert!(!shown(&row(600, 3)));
    assert!(!shown(&row(20, 7)));
}
