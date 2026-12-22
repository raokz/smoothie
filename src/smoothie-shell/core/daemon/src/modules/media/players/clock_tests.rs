use super::clock::Clock;

const LENGTH: f64 = 195.0;

fn playing_from(position: f64, now: f64) -> Clock {
    let mut clock = Clock::fresh("song".into(), None, true, now);
    clock.announced(position, true, LENGTH, now);
    clock
}

fn asked(clock: &mut Clock, reported: f64, playing: bool, now: f64) -> f64 {
    clock
        .take_reading(Some(reported), playing, LENGTH, now)
        .unwrap()
}

#[track_caller]
fn assert_near(position: f64, expected: f64) {
    assert!(
        (position - expected).abs() < 1e-6,
        "{position}, not {expected}"
    );
}

#[test]
fn a_late_start_announced_near_zero_restarts_the_count() {
    let mut clock = Clock::fresh("song".into(), Some(0.0), true, 100.0);
    asked(&mut clock, 0.0, true, 102.0);
    clock.announced(0.02, true, LENGTH, 102.5);
    assert_near(asked(&mut clock, 0.0, true, 103.0), 0.52);
    assert_near(asked(&mut clock, 0.0, true, 110.0), 7.52);
}

#[test]
fn whole_second_reports_keep_the_exact_position() {
    let mut clock = playing_from(10.9, 100.0);
    assert_near(asked(&mut clock, 10.0, true, 100.05), 10.95);
    assert_near(asked(&mut clock, 12.0, true, 102.0), 12.9);
    assert_near(asked(&mut clock, 12.0, false, 102.05), 12.95);
}

#[test]
fn a_whole_second_report_past_the_count_moves_it() {
    let mut clock = playing_from(10.0, 100.0);
    assert_near(asked(&mut clock, 40.0, true, 102.0), 40.0);
}

#[test]
fn a_zero_just_after_the_start_does_not_restart_the_count() {
    let mut clock = playing_from(0.6, 100.0);
    assert_near(asked(&mut clock, 0.0, true, 100.8), 1.4);
    assert_near(asked(&mut clock, 0.0, true, 103.0), 3.6);
}

#[test]
fn a_pause_is_not_counted_when_the_player_always_says_zero() {
    let mut clock = Clock::fresh("song".into(), Some(0.0), true, 0.0);
    asked(&mut clock, 0.0, true, 0.0);
    assert_near(asked(&mut clock, 0.0, false, 100.0), 100.0);
    assert_near(asked(&mut clock, 0.0, true, 160.0), 100.0);
    assert_near(asked(&mut clock, 0.0, true, 165.0), 105.0);
}

#[test]
fn a_pause_right_after_the_start_is_not_counted() {
    let mut clock = Clock::fresh("song".into(), Some(0.0), true, 0.0);
    asked(&mut clock, 0.0, true, 0.0);
    asked(&mut clock, 0.0, false, 1.2);
    asked(&mut clock, 0.0, true, 30.0);
    assert_near(asked(&mut clock, 0.0, true, 32.0), 3.2);
}

#[test]
fn a_jump_back_lands_on_the_reported_second() {
    let mut clock = playing_from(50.4, 100.0);
    asked(&mut clock, 50.0, false, 100.0);
    assert_near(asked(&mut clock, 30.0, false, 105.0), 30.0);
    assert_near(asked(&mut clock, 30.0, false, 110.0), 30.0);
}

#[test]
fn a_count_slightly_ahead_is_held_to_the_end_of_the_reported_second() {
    let mut clock = playing_from(10.5, 100.0);
    assert_near(asked(&mut clock, 11.0, true, 102.0), 12.0);
}

#[test]
fn a_stall_before_a_pause_is_not_counted_when_the_player_tells_its_position() {
    let mut clock = playing_from(50.25, 100.0);
    assert_near(asked(&mut clock, 50.25, false, 105.0), 50.25);
}
