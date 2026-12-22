use std::fmt::Write as _;
use std::time::Duration;

use serde_json::{Value, json};

use super::machine::Machine;
use crate::mailbox::CmdError;
use crate::modules::theme::settings_file::{
    Entry, IDLE_BATTERY_TIMES, IDLE_CHARGER_TIMES, IDLE_DIM, IDLE_LOCK, IDLE_ON_BATTERY,
    IDLE_ON_CHARGER, IDLE_SCREEN_OFF, IDLE_SLEEP, IdleSetting, IdleTimes,
};

const LONGEST: Duration = Duration::from_hours(24);
const KEYBOARD_DIM_LAG: Duration = Duration::from_secs(3);
const FILE_HEAD: &str =
    "# Per machine, not in git. smoothie-core rewrites this from Settings > Lock & Sleep.\n";
const POWERED_BY: &str = "smoothie-powered-by";
const DIM_SCREEN: &str = "smoothie-idle-dim dim screen";
const DIM_KEYBOARD: &str = "smoothie-idle-dim dim keyboard";
const UNDIM: &str = "smoothie-idle-dim undim";
const LOCK_UNLESS_PLAYING: &str =
    "playerctl -a status 2>/dev/null | grep -q Playing || loginctl lock-session";
const SCREEN_OFF_UNLESS_PLAYING: &str = "playerctl -a status 2>/dev/null | grep -q Playing || \
                                         hyprctl dispatch 'hl.dsp.dpms({ action = \"off\" })'";
const SCREEN_BACK_ON: &str =
    "hyprctl dispatch 'hl.dsp.dpms({ action = \"on\" })' && smoothie-idle-dim undim";
const SLEEP_UNLESS_HELD: &str = "smoothie-idle-sleep";
const SLEEP_NO_LONGER_DUE: &str = "smoothie-shell-send send power back";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PoweredBy {
    Battery,
    Charger,
}

impl PoweredBy {
    pub(super) const EACH: [PoweredBy; 2] = [PoweredBy::Battery, PoweredBy::Charger];

    pub(super) fn key(self) -> &'static str {
        match self {
            PoweredBy::Battery => IDLE_BATTERY_TIMES,
            PoweredBy::Charger => IDLE_CHARGER_TIMES,
        }
    }

    pub(super) fn table(self) -> &'static str {
        match self {
            PoweredBy::Battery => IDLE_ON_BATTERY,
            PoweredBy::Charger => IDLE_ON_CHARGER,
        }
    }

    fn checked_as(self) -> &'static str {
        match self {
            PoweredBy::Battery => "battery",
            PoweredBy::Charger => "charger",
        }
    }

    #[must_use]
    fn check(self) -> String {
        format!(
            "{} {}",
            smoothie_prefix::libexec().join(POWERED_BY).display(),
            self.checked_as()
        )
    }

    fn saved(self, setting: &IdleSetting) -> &IdleTimes {
        match self {
            PoweredBy::Battery => &setting.on_battery,
            PoweredBy::Charger => &setting.on_charger,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Supplies {
    ChargerOnly,
    BatteryAndCharger,
}

impl Supplies {
    #[must_use]
    pub(super) fn of_machine(has_battery: bool) -> Supplies {
        if has_battery {
            Supplies::BatteryAndCharger
        } else {
            Supplies::ChargerOnly
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Dim,
    Lock,
    ScreenOff,
    Sleep,
}

impl Step {
    const IN_ORDER: [Step; 4] = [Step::Dim, Step::Lock, Step::ScreenOff, Step::Sleep];

    fn key(self) -> &'static str {
        match self {
            Step::Dim => IDLE_DIM,
            Step::Lock => IDLE_LOCK,
            Step::ScreenOff => IDLE_SCREEN_OFF,
            Step::Sleep => IDLE_SLEEP,
        }
    }

    fn default_after(self, machine: Machine, powered_by: PoweredBy) -> Option<Duration> {
        if self == Step::Sleep && machine == Machine::Virtual {
            return None;
        }
        let [dim, lock, screen_off, sleep] = match powered_by {
            PoweredBy::Battery => [120, 300, 330, 900],
            PoweredBy::Charger => [300, 600, 630, 1800],
        };
        let seconds = match self {
            Step::Dim => dim,
            Step::Lock => lock,
            Step::ScreenOff => screen_off,
            Step::Sleep => sleep,
        };
        Some(Duration::from_secs(seconds))
    }

    fn saved(self, times: &IdleTimes) -> Option<i64> {
        match self {
            Step::Dim => times.dim,
            Step::Lock => times.lock,
            Step::ScreenOff => times.screen_off,
            Step::Sleep => times.sleep,
        }
    }

    fn listeners(self, after: Duration, only_on: Option<PoweredBy>) -> Vec<Listener> {
        let listener = |at, on_timeout, on_resume| Listener {
            after: at,
            only_on,
            on_timeout,
            on_resume,
        };
        match self {
            Step::Dim => vec![
                listener(after, DIM_SCREEN, Some(UNDIM)),
                listener(after + KEYBOARD_DIM_LAG, DIM_KEYBOARD, Some(UNDIM)),
            ],
            Step::Lock => vec![listener(after, LOCK_UNLESS_PLAYING, None)],
            Step::ScreenOff => vec![listener(
                after,
                SCREEN_OFF_UNLESS_PLAYING,
                Some(SCREEN_BACK_ON),
            )],
            Step::Sleep => vec![listener(
                after,
                SLEEP_UNLESS_HELD,
                Some(SLEEP_NO_LONGER_DUE),
            )],
        }
    }
}

struct Listener {
    after: Duration,
    only_on: Option<PoweredBy>,
    on_timeout: &'static str,
    on_resume: Option<&'static str>,
}

impl Listener {
    fn on_timeout(&self) -> String {
        match self.only_on {
            Some(powered_by) => format!("{} && ({})", powered_by.check(), self.on_timeout),
            None => self.on_timeout.to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Steps {
    after: [Option<Duration>; 4],
}

impl Steps {
    #[must_use]
    fn in_effect(setting: &IdleSetting, machine: Machine, powered_by: PoweredBy) -> Steps {
        let own = powered_by.saved(setting);
        Steps {
            after: Step::IN_ORDER.map(|step| {
                Saved::of(step.saved(own))
                    .or_else(|| Saved::of(step.saved(&setting.both)))
                    .map_or_else(|| step.default_after(machine, powered_by), Saved::after)
            }),
        }
    }

    fn asked(args: &Value) -> bool {
        Step::IN_ORDER
            .iter()
            .any(|step| args.get(step.key()).is_some())
    }

    pub(super) fn changed_by(self, args: &Value) -> Result<Steps, CmdError> {
        if !Steps::asked(args) {
            return Err(CmdError::bad_request(
                "a set of steps: {dim?, lock?, screen_off?, sleep?}".into(),
            ));
        }
        let mut changed = self;
        for (slot, step) in changed.after.iter_mut().zip(Step::IN_ORDER) {
            let Some(asked) = args.get(step.key()) else {
                continue;
            };
            *slot = after_asked(step, asked)?;
        }
        if !changed.in_order() {
            return Err(CmdError::bad_request(
                "each step comes no sooner than the one before it: dim, lock, screen_off, sleep"
                    .into(),
            ));
        }
        Ok(changed)
    }

    fn in_order(&self) -> bool {
        let set: Vec<Duration> = self.after.iter().flatten().copied().collect();
        set.windows(2).all(|pair| pair[0] <= pair[1])
    }

    #[must_use]
    pub(super) fn entries_changed_from(&self, before: Steps) -> Vec<(&'static str, Entry)> {
        Step::IN_ORDER
            .iter()
            .zip(self.after.iter().zip(before.after))
            .filter(|(_, (after, was))| **after != *was)
            .map(|(step, (after, _))| (step.key(), Entry::Integer(seconds(*after))))
            .collect()
    }

    #[must_use]
    fn published(&self) -> Value {
        let mut published = json!({});
        for (step, after) in Step::IN_ORDER.iter().zip(self.after) {
            published[step.key()] = seconds(after).into();
        }
        published
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StepSets {
    on_battery: Option<Steps>,
    on_charger: Steps,
}

impl StepSets {
    #[must_use]
    pub(super) fn in_effect(
        setting: &IdleSetting,
        machine: Machine,
        supplies: Supplies,
    ) -> StepSets {
        StepSets {
            on_battery: (supplies == Supplies::BatteryAndCharger)
                .then(|| Steps::in_effect(setting, machine, PoweredBy::Battery)),
            on_charger: Steps::in_effect(setting, machine, PoweredBy::Charger),
        }
    }

    #[must_use]
    pub(super) fn of(&self, powered_by: PoweredBy) -> Option<Steps> {
        match powered_by {
            PoweredBy::Battery => self.on_battery,
            PoweredBy::Charger => Some(self.on_charger),
        }
    }

    fn each(&self) -> Vec<(PoweredBy, Steps)> {
        PoweredBy::EACH
            .into_iter()
            .filter_map(|powered_by| Some((powered_by, self.of(powered_by)?)))
            .collect()
    }

    #[must_use]
    pub(super) fn published(&self) -> Value {
        let mut published = json!({});
        for (powered_by, steps) in self.each() {
            published[powered_by.key()] = steps.published();
        }
        published
    }

    fn listeners(&self) -> Vec<Listener> {
        let sets = self.each();
        let mut listeners = Vec::new();
        for (index, step) in Step::IN_ORDER.into_iter().enumerate() {
            let afters: Vec<(PoweredBy, Duration)> = sets
                .iter()
                .filter_map(|(powered_by, steps)| Some((*powered_by, steps.after[index]?)))
                .collect();
            let mut times: Vec<Duration> = afters.iter().map(|(_, after)| *after).collect();
            times.sort_unstable();
            times.dedup();
            for after in times {
                let due: Vec<PoweredBy> = afters
                    .iter()
                    .filter(|(_, due_after)| *due_after <= after)
                    .map(|(powered_by, _)| *powered_by)
                    .collect();
                let only_on = if due.len() == sets.len() {
                    None
                } else {
                    due.first().copied()
                };
                listeners.extend(step.listeners(after, only_on));
            }
        }
        listeners
    }

    #[must_use]
    pub(super) fn hypridle_text(&self) -> String {
        let mut text = String::from(FILE_HEAD);
        for listener in self.listeners() {
            write!(
                text,
                "\nlistener {{\n    timeout = {}\n    on-timeout = {}\n",
                listener.after.as_secs(),
                listener.on_timeout()
            )
            .expect("writing to a String never fails");
            if let Some(on_resume) = listener.on_resume {
                writeln!(text, "    on-resume = {on_resume}")
                    .expect("writing to a String never fails");
            }
            text.push_str("}\n");
        }
        text
    }
}

#[derive(Clone, Copy)]
enum Saved {
    Off,
    After(Duration),
}

impl Saved {
    fn of(seconds: Option<i64>) -> Option<Saved> {
        let after = Duration::from_secs(u64::try_from(seconds?).ok()?);
        if after.is_zero() {
            return Some(Saved::Off);
        }
        (after <= LONGEST).then_some(Saved::After(after))
    }

    fn after(self) -> Option<Duration> {
        match self {
            Saved::Off => None,
            Saved::After(after) => Some(after),
        }
    }
}

fn after_asked(step: Step, asked: &Value) -> Result<Option<Duration>, CmdError> {
    let after = asked
        .as_u64()
        .map(Duration::from_secs)
        .filter(|after| *after <= LONGEST)
        .ok_or_else(|| {
            CmdError::bad_request(format!(
                "{}: whole seconds, 0 (never) to {}",
                step.key(),
                LONGEST.as_secs()
            ))
        })?;
    Ok((!after.is_zero()).then_some(after))
}

fn seconds(after: Option<Duration>) -> i64 {
    after.map_or(0, |after| {
        i64::try_from(after.as_secs()).expect("a step is at most a day long")
    })
}

#[cfg(test)]
mod tests;
