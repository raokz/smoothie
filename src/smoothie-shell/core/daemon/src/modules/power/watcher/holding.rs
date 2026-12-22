use std::sync::Arc;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::super::holds::{Due, HOT_CELSIUS, HoldId, Holds, Limits, Next};
use super::Watcher;
use crate::mailbox::{Caller, Cmd, CmdError};
use crate::util::machine_sleep::machine_sleeps;
use crate::util::sleep_until;
use smoothie_power_state::battery::DISCHARGING;
use smoothie_power_state::lid;

const INHIBITORS_TOPIC: &str = "power.inhibitors";
const POWER_MENU: &str = "session";

impl Watcher {
    pub(super) async fn holding_command(&mut self, cmd: &Cmd) -> Result<Value, CmdError> {
        match cmd.verb.as_str() {
            "power.inhibit" => {
                let made = self
                    .holds
                    .inhibitors
                    .inhibit(&self.ctx.hub, cmd.from, &cmd.args)?;
                self.holds_changed();
                Ok(made)
            }
            "power.release" => {
                let released = self.holds.inhibitors.release(cmd.from, &cmd.args)?;
                self.holds_changed();
                Ok(released)
            }
            "power.lid_shut_held" => {
                only_core(cmd.from)?;
                self.sleep_due(Due::ShutLid).await;
                Ok(json!({}))
            }
            "power.front" => self.front(&cmd.args).await,
            other => Err(CmdError::unknown(format!("no command {other}"))),
        }
    }

    async fn front(&mut self, args: &Value) -> Result<Value, CmdError> {
        let words: Vec<&str> = args["words"]
            .as_array()
            .map(|words| words.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        match words.as_slice() {
            ["idle-sleep"] => self.sleep_due(Due::Idle).await,
            ["key"] => self.power_key().await,
            ["back"] => {
                self.holds.sleep.idle_ended();
                self.publish_inhibitors();
            }
            _ => {
                return Err(CmdError::bad_request(
                    "words: idle-sleep, key, or back".into(),
                ));
            }
        }
        Ok(json!({}))
    }

    pub(super) fn publish_inhibitors(&self) {
        let mut topic = self.holds.inhibitors.topic();
        topic["due"] = self.holds.sleep.now_due().map(Due::word).into();
        self.ctx.state(INHIBITORS_TOPIC, topic);
    }

    pub(super) async fn holds_woke(&mut self, wake: HoldsWake) {
        match wake {
            HoldsWake::HolderGone(id) => {
                self.holds.inhibitors.dropped(id);
                self.holds_changed();
            }
            HoldsWake::GraceOver => {
                let Holds { inhibitors, sleep } = &mut self.holds;
                let next = sleep.grace_over(|what| inhibitors.holding(what));
                self.follow(next);
            }
            HoldsWake::CheckDue => {
                let limits = self.limits().await;
                let next = self.holds.sleep.checked(limits, Instant::now());
                self.follow(next);
            }
        }
    }

    fn holds_changed(&mut self) {
        let Holds { inhibitors, sleep } = &mut self.holds;
        sleep.holds_changed(|what| inhibitors.holding(what), Instant::now());
        self.publish_inhibitors();
    }

    async fn sleep_due(&mut self, due: Due) {
        let limits = self.limits().await;
        let Holds { inhibitors, sleep } = &mut self.holds;
        let next = sleep.due(due, |what| inhibitors.holding(what), limits, Instant::now());
        self.follow(next);
    }

    async fn power_key(&self) {
        let sys = Arc::clone(&self.sys);
        let own_battery = tokio::task::spawn_blocking(move || sys.batteries().is_some())
            .await
            .unwrap_or(true);
        if own_battery {
            self.sleep_now();
        } else {
            self.ctx.event(
                "ui",
                "ui.toggle",
                json!({ "panel": POWER_MENU, "args": [] }),
            );
        }
    }

    fn follow(&self, next: Next) {
        self.publish_inhibitors();
        if next != Next::Wait {
            self.sleep_now();
        }
    }

    fn sleep_now(&self) {
        if self.ctx.acting().is_err() {
            return log::info!("power: sleep is due; an observing core leaves it");
        }
        if !self.ctx.reaches_the_session() {
            return log::info!("power: sleep is due; a dev or test core leaves it to the live one");
        }
        machine_sleeps("power");
    }

    async fn limits(&self) -> Limits {
        let sys = Arc::clone(&self.sys);
        let levels = self.levels;
        tokio::task::spawn_blocking(move || {
            let battery_low = sys.batteries().is_some_and(|batteries| {
                batteries.status() == DISCHARGING && levels.is_low(batteries.percent())
            });
            let hot_under_a_shut_lid = lid::is_shut(&sys.root)
                && sys.cpu_temp().is_some_and(|celsius| celsius >= HOT_CELSIUS);
            Limits {
                battery_low,
                hot_under_a_shut_lid,
            }
        })
        .await
        .unwrap_or_default()
    }
}

pub(super) enum HoldsWake {
    HolderGone(HoldId),
    GraceOver,
    CheckDue,
}

pub(super) async fn next_holds_wake(holds: &mut Holds) -> HoldsWake {
    let Holds { inhibitors, sleep } = holds;
    tokio::select! {
        id = inhibitors.holder_gone() => HoldsWake::HolderGone(id),
        () = sleep_until(sleep.grace_at()) => HoldsWake::GraceOver,
        () = sleep_until(sleep.check_at()) => HoldsWake::CheckDue,
    }
}

fn only_core(from: Caller) -> Result<(), CmdError> {
    if from.is_core() {
        Ok(())
    } else {
        Err(CmdError::denied("only core's own modules may".into()))
    }
}
