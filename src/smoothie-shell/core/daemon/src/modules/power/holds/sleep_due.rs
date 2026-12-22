use std::time::Duration;

use tokio::time::Instant;

use super::What;

const GRACE: Duration = Duration::from_mins(1);
const CHECK_EVERY: Duration = Duration::from_secs(30);
const HOLD_AT_MOST: Duration = Duration::from_hours(3);
const HOT_CHECKS_IN_A_ROW: u32 = 3;
pub(crate) const HOT_CELSIUS: f64 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Sleep,
    Wait,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Due {
    Idle,
    ShutLid,
}

impl Due {
    pub(crate) const fn held_by(self) -> What {
        match self {
            Due::Idle => What::Sleep,
            Due::ShutLid => What::SleepAndLid,
        }
    }

    pub(crate) const fn word(self) -> &'static str {
        match self {
            Due::Idle => "idle",
            Due::ShutLid => "lid",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Limits {
    pub battery_low: bool,
    pub hot_under_a_shut_lid: bool,
}

#[derive(Default)]
pub(crate) struct SleepDue {
    due: Option<Due>,
    since: Option<Instant>,
    grace_at: Option<Instant>,
    check_at: Option<Instant>,
    hot_checks: u32,
}

impl SleepDue {
    pub(crate) fn due(
        &mut self,
        due: Due,
        held: impl Fn(What) -> bool,
        limits: Limits,
        now: Instant,
    ) -> Next {
        let due = self.due.map_or(due, |already| already.max(due));
        if !held(due.held_by()) || limits.battery_low {
            return self.slept();
        }
        self.due = Some(due);
        if self.since.is_none() {
            self.since = Some(now);
            self.hot_checks = 0;
            self.check_at = Some(now + CHECK_EVERY);
        }
        self.grace_at = None;
        Next::Wait
    }

    pub(crate) fn holds_changed(&mut self, held: impl Fn(What) -> bool, now: Instant) {
        let Some(due) = self.due else {
            return;
        };
        if held(due.held_by()) {
            self.grace_at = None;
        } else {
            self.grace_at.get_or_insert(now + GRACE);
        }
    }

    pub(crate) fn grace_over(&mut self, held: impl Fn(What) -> bool) -> Next {
        self.grace_at = None;
        match self.due {
            Some(due) if !held(due.held_by()) => self.slept(),
            _ => Next::Wait,
        }
    }

    pub(crate) fn checked(&mut self, limits: Limits, now: Instant) -> Next {
        let Some(since) = self.since else {
            self.check_at = None;
            return Next::Wait;
        };
        self.hot_checks = if limits.hot_under_a_shut_lid {
            self.hot_checks + 1
        } else {
            0
        };
        if now.duration_since(since) > HOLD_AT_MOST
            || limits.battery_low
            || self.hot_checks >= HOT_CHECKS_IN_A_ROW
        {
            return self.slept();
        }
        self.check_at = Some(now + CHECK_EVERY);
        Next::Wait
    }

    pub(crate) fn lid_opened(&mut self) {
        if self.due == Some(Due::ShutLid) {
            self.no_longer_due();
        }
    }

    pub(crate) fn idle_ended(&mut self) {
        if self.due == Some(Due::Idle) {
            self.no_longer_due();
        }
    }

    fn no_longer_due(&mut self) {
        *self = SleepDue::default();
    }

    fn slept(&mut self) -> Next {
        self.no_longer_due();
        Next::Sleep
    }

    pub(crate) const fn now_due(&self) -> Option<Due> {
        self.due
    }

    pub(crate) const fn grace_at(&self) -> Option<Instant> {
        self.grace_at
    }

    pub(crate) const fn check_at(&self) -> Option<Instant> {
        self.check_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn any(_: What) -> bool {
        true
    }

    fn none(_: What) -> bool {
        false
    }

    fn sleep_only(what: What) -> bool {
        what == What::Sleep
    }

    const CALM: Limits = Limits {
        battery_low: false,
        hot_under_a_shut_lid: false,
    };

    #[test]
    fn sleep_due_with_nothing_held_or_a_low_battery_sleeps_at_once() {
        let now = Instant::now();
        let low = Limits {
            battery_low: true,
            ..CALM
        };
        assert_eq!(
            SleepDue::default().due(Due::Idle, none, CALM, now),
            Next::Sleep
        );
        assert_eq!(
            SleepDue::default().due(Due::Idle, any, low, now),
            Next::Sleep
        );
    }

    #[test]
    fn held_sleep_waits_for_the_last_hold_and_a_minute_more() {
        let now = Instant::now();
        let mut due = SleepDue::default();
        assert_eq!(due.due(Due::Idle, any, CALM, now), Next::Wait);
        assert_eq!(due.grace_at(), None);
        due.holds_changed(none, now);
        assert_eq!(due.grace_at(), Some(now + GRACE));
        due.holds_changed(any, now + Duration::from_secs(10));
        assert_eq!(due.grace_at(), None);
        due.holds_changed(none, now + Duration::from_secs(20));
        assert_eq!(due.grace_over(none), Next::Sleep);
        assert_eq!(due.check_at(), None);
    }

    #[test]
    fn a_hold_ending_while_sleep_is_not_due_changes_nothing() {
        let mut due = SleepDue::default();
        due.holds_changed(none, Instant::now());
        assert_eq!(due.grace_at(), None);
        assert_eq!(due.grace_over(none), Next::Wait);
    }

    #[test]
    fn a_hold_is_overridden_after_three_hours_on_a_low_battery_or_hot_under_the_lid() {
        let start = Instant::now();
        let mut due = SleepDue::default();
        due.due(Due::Idle, any, CALM, start);
        assert_eq!(due.checked(CALM, start + CHECK_EVERY), Next::Wait);
        assert_eq!(
            due.checked(CALM, start + HOLD_AT_MOST + CHECK_EVERY),
            Next::Sleep
        );

        due.due(Due::Idle, any, CALM, start);
        let low = Limits {
            battery_low: true,
            ..CALM
        };
        assert_eq!(due.checked(low, start + CHECK_EVERY), Next::Sleep);

        due.due(Due::Idle, any, CALM, start);
        let hot = Limits {
            hot_under_a_shut_lid: true,
            ..CALM
        };
        assert_eq!(due.checked(hot, start), Next::Wait);
        assert_eq!(due.checked(CALM, start), Next::Wait);
        assert_eq!(due.checked(hot, start), Next::Wait);
        assert_eq!(due.checked(hot, start), Next::Wait);
        assert_eq!(due.checked(hot, start), Next::Sleep);
    }

    #[test]
    fn coming_back_ends_what_was_due() {
        let now = Instant::now();
        let mut due = SleepDue::default();
        due.due(Due::Idle, any, CALM, now);
        due.idle_ended();
        assert_eq!(due.check_at(), None);
        assert_eq!(due.checked(CALM, now + HOLD_AT_MOST * 2), Next::Wait);
    }

    #[test]
    fn a_held_shut_lid_counts_only_lid_holds() {
        let now = Instant::now();
        let mut due = SleepDue::default();
        assert_eq!(due.due(Due::ShutLid, sleep_only, CALM, now), Next::Sleep);
        assert_eq!(due.due(Due::ShutLid, any, CALM, now), Next::Wait);
        due.holds_changed(sleep_only, now);
        assert_eq!(due.grace_at(), Some(now + GRACE));
        assert_eq!(due.grace_over(sleep_only), Next::Sleep);
    }

    #[test]
    fn an_idle_sleep_does_not_loosen_a_held_shut_lid_and_opening_ends_only_the_lid() {
        let now = Instant::now();
        let mut due = SleepDue::default();
        due.due(Due::ShutLid, any, CALM, now);
        assert_eq!(due.due(Due::Idle, sleep_only, CALM, now), Next::Sleep);

        due.due(Due::Idle, any, CALM, now);
        due.lid_opened();
        assert_eq!(due.now_due(), Some(Due::Idle));
        due.due(Due::ShutLid, any, CALM, now);
        due.idle_ended();
        assert_eq!(due.now_due(), Some(Due::ShutLid));
        due.lid_opened();
        assert_eq!(due.now_due(), None);
    }
}
