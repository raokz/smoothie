use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use super::daemon::Effects;
use super::info::{self, PoweredBy};
use super::input_use::InputUse;
use super::sys::Sys;

const BOOST_PREFERENCE: &str = "performance";
pub(super) const HOLD: Duration = Duration::from_millis(1500);

pub(super) struct Boost {
    sys: Arc<Sys>,
    acting: bool,
    following: Option<(String, PoweredBy)>,
    rest: Option<&'static str>,
    input: InputUse,
    touched_until: Option<Instant>,
    boosted: bool,
}

impl Boost {
    pub(super) fn new(sys: Arc<Sys>, effects: &Effects) -> Boost {
        Boost {
            sys,
            acting: matches!(effects, Effects::Act(_)),
            following: None,
            rest: None,
            input: InputUse::Resting,
            touched_until: None,
            boosted: false,
        }
    }

    pub(super) fn touched_until(&self) -> Option<Instant> {
        self.touched_until
    }

    pub(super) async fn follow(&mut self, profile: &str, powered_by: PoweredBy) {
        let followed = self
            .following
            .as_ref()
            .is_some_and(|(mode, source)| mode == profile && *source == powered_by);
        if !self.acting || followed {
            return;
        }
        self.following = Some((profile.to_owned(), powered_by));
        self.rest = info::resting_preference(profile, powered_by);
        self.boosted = self.can_boost() && self.held();
        let Some(rest) = self.rest else { return };
        let now = if self.boosted { BOOST_PREFERENCE } else { rest };
        self.set_preference(now).await;
    }

    pub(super) async fn input_changed(&mut self, input: InputUse) {
        self.input = input;
        match input {
            InputUse::InUse => self.boost().await,
            InputUse::Resting => self.rest_unless_held().await,
        }
    }

    pub(super) async fn touched(&mut self) {
        if self.can_boost() {
            self.touched_until = Some(Instant::now() + HOLD);
            self.boost().await;
        }
    }

    pub(super) async fn touch_ran_out(&mut self) {
        self.touched_until = None;
        self.rest_unless_held().await;
    }

    fn can_boost(&self) -> bool {
        self.rest.is_some_and(|rest| rest != BOOST_PREFERENCE)
    }

    fn held(&self) -> bool {
        self.input == InputUse::InUse || self.touched_until.is_some()
    }

    async fn boost(&mut self) {
        if self.can_boost() && !self.boosted {
            self.boosted = true;
            self.set_preference(BOOST_PREFERENCE).await;
        }
    }

    async fn rest_unless_held(&mut self) {
        if !self.boosted || self.held() {
            return;
        }
        self.boosted = false;
        if let Some(rest) = self.rest {
            self.set_preference(rest).await;
        }
    }

    async fn set_preference(&self, preference: &'static str) {
        let sys = Arc::clone(&self.sys);
        let set = tokio::task::spawn_blocking(move || {
            sys.set_energy_preference_where_allowed(preference);
        });
        if let Err(e) = set.await {
            log::warn!("power: energy preference: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::Path;
    use std::path::PathBuf;
    use std::process;

    use super::*;

    const PREFERENCE: &str = "sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference";

    struct Machine {
        root: PathBuf,
    }

    impl Machine {
        fn resting_at(preference: &str, tag: &str) -> Machine {
            let root = env::temp_dir().join(format!("smoothie-core-boost-{tag}-{}", process::id()));
            let file = root.join(PREFERENCE);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, preference).unwrap();
            Machine { root }
        }

        fn boost(&self) -> Boost {
            let root: &Path = &self.root;
            Boost {
                sys: Arc::new(Sys::new(root.into(), root.into(), root.into())),
                acting: true,
                following: None,
                rest: None,
                input: InputUse::Resting,
                touched_until: None,
                boosted: false,
            }
        }

        fn preference(&self) -> String {
            fs::read_to_string(self.root.join(PREFERENCE)).unwrap()
        }
    }

    impl Drop for Machine {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.root).ok();
        }
    }

    #[tokio::test]
    async fn a_touch_boosts_until_the_hold_runs_out() {
        let machine = Machine::resting_at("balance_power", "touch");
        let mut boost = machine.boost();
        boost.follow("balanced", PoweredBy::Battery).await;
        boost.touched().await;
        assert_eq!(machine.preference(), BOOST_PREFERENCE);
        let first_hold = boost.touched_until().unwrap();
        boost.touched().await;
        assert!(boost.touched_until().unwrap() > first_hold);
        boost.touch_ran_out().await;
        assert_eq!(machine.preference(), "balance_power");
        assert_eq!(boost.touched_until(), None);
    }

    #[tokio::test]
    async fn a_touch_changes_nothing_before_a_mode_is_followed_or_in_performance() {
        let machine = Machine::resting_at("performance", "fast");
        let mut boost = machine.boost();
        boost.touched().await;
        assert_eq!(boost.touched_until(), None);
        boost.follow("performance", PoweredBy::Charger).await;
        boost.touched().await;
        assert_eq!(boost.touched_until(), None);
    }

    #[tokio::test]
    async fn input_boosts_until_it_rests() {
        let machine = Machine::resting_at("balance_power", "input");
        let mut boost = machine.boost();
        boost.follow("balanced", PoweredBy::Battery).await;
        boost.input_changed(InputUse::InUse).await;
        assert_eq!(machine.preference(), BOOST_PREFERENCE);
        boost.input_changed(InputUse::Resting).await;
        assert_eq!(machine.preference(), "balance_power");
    }

    #[tokio::test]
    async fn the_boost_rests_only_once_both_input_and_the_touchpad_do() {
        let machine = Machine::resting_at("balance_power", "both");
        let mut boost = machine.boost();
        boost.follow("balanced", PoweredBy::Battery).await;
        boost.touched().await;
        boost.input_changed(InputUse::InUse).await;
        boost.touch_ran_out().await;
        assert_eq!(machine.preference(), BOOST_PREFERENCE);
        boost.touched().await;
        boost.input_changed(InputUse::Resting).await;
        assert_eq!(machine.preference(), BOOST_PREFERENCE);
        boost.touch_ran_out().await;
        assert_eq!(machine.preference(), "balance_power");
    }

    #[tokio::test]
    async fn input_already_in_use_boosts_once_the_mode_leaves_performance() {
        let machine = Machine::resting_at("performance", "leaves");
        let mut boost = machine.boost();
        boost.follow("performance", PoweredBy::Charger).await;
        boost.input_changed(InputUse::InUse).await;
        boost.follow("balanced", PoweredBy::Battery).await;
        assert_eq!(machine.preference(), BOOST_PREFERENCE);
        boost.input_changed(InputUse::Resting).await;
        assert_eq!(machine.preference(), "balance_power");
    }
}
