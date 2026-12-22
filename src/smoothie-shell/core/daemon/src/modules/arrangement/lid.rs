use std::path::Path;
use std::time::Duration;

use serde_json::json;
use tokio::process::Command as AsyncCommand;
use tokio::task;
use tokio::time;

use super::arranging::{Arranged, Arranging, Lighting, NotApplied};
use super::layout_file::Lid as ShutWithOthers;
use super::rules::Lid;
use crate::hub::Hub;
use crate::modules::hypr::socket;
use crate::modules::idle::{self, ShutAlone};
use crate::util::machine_sleep::machine_sleeps;

const ACPI_CATCHES_UP: Duration = Duration::from_millis(200);
const LOGINCTL: &str = "loginctl";
const LOCK_SESSION: &str = "lock-session";
const SCREEN_OFF: &str = r#"hl.dsp.dpms({ action = "off" })"#;
const SCREEN_ON: &str = r#"hl.dsp.dpms({ action = "on" })"#;
const INHIBITORS_TOPIC: &str = "power.inhibitors";
pub(super) const LID_TOPIC: &str = "arrangement.lid";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShutLid {
    OthersCarryOn,
    KeptAwake,
    Sleep,
    LockAndDark,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OpenedLid {
    ScreenOn,
    Nothing,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Around {
    pub others_lit: bool,
    pub with_others: ShutWithOthers,
    pub alone: ShutAlone,
    pub kept_awake: bool,
}

#[must_use]
pub(super) fn shut_lid_does(around: Around) -> ShutLid {
    if around.others_lit && around.with_others == ShutWithOthers::Keep {
        return ShutLid::OthersCarryOn;
    }
    if around.kept_awake {
        return ShutLid::KeptAwake;
    }
    if around.others_lit {
        return ShutLid::Sleep;
    }
    match around.alone {
        ShutAlone::Sleep => ShutLid::Sleep,
        ShutAlone::Lock => ShutLid::LockAndDark,
        ShutAlone::Nothing => ShutLid::Dark,
    }
}

#[must_use]
pub(super) fn opened_lid_does(darkened_while_held: bool, alone: ShutAlone) -> OpenedLid {
    if darkened_while_held || alone != ShutAlone::Sleep {
        OpenedLid::ScreenOn
    } else {
        OpenedLid::Nothing
    }
}

struct Wishes {
    alone: ShutAlone,
    lid_held: bool,
    lid_due: bool,
}

fn wishes_read(hub: &Hub, core_dir: &Path) -> Wishes {
    let inhibitors = hub.get(INHIBITORS_TOPIC).unwrap_or_default();
    Wishes {
        alone: idle::shut_alone(hub, core_dir),
        lid_held: inhibitors["lid"] == true,
        lid_due: inhibitors["due"] == "lid",
    }
}

async fn screen(code: &str) {
    if let Err(error) = socket::dispatch(code).await {
        log::warn!("arrangement: {code}: {error}");
    }
}

impl Arranging {
    pub(super) async fn lid_moved(&mut self) {
        time::sleep(ACPI_CATCHES_UP).await;
        let Some(connected) = self.read_screens().await else {
            return;
        };
        if self.lid == Lid::Open {
            self.lid_opened().await;
        }
        if self.arrived_with(connected).await == Arranged::AsBefore {
            self.lid_followed().await;
        }
        self.publish();
        if self.lid == Lid::Shut {
            self.lid_shut().await;
        }
    }

    async fn lid_followed(&mut self) {
        let layout = self.in_effect().clone();
        match self
            .applied(&layout, &layout, Lighting::UnderTheLidWillDo)
            .await
        {
            Ok(()) => {}
            Err(NotApplied::WouldGoDark) => {
                log::info!("arrangement: the lid would leave nothing lit; left as it is");
            }
            Err(NotApplied::Failed(text)) => {
                log::warn!("arrangement: following the lid: {text}");
                self.shown_after_a_failure(&layout, false).await;
            }
        }
    }

    async fn wishes(&self) -> Option<Wishes> {
        let hub = self.ctx.hub.clone();
        let core_dir = self.ctx.opts.dir.clone();
        match task::spawn_blocking(move || wishes_read(&hub, &core_dir)).await {
            Ok(wishes) => Some(wishes),
            Err(error) => {
                log::warn!("arrangement: reading what the lid should do: {error}");
                None
            }
        }
    }

    async fn lid_opened(&mut self) {
        let darkened_while_held = std::mem::take(&mut self.darkened_while_held);
        let Some(wishes) = self.wishes().await else {
            return;
        };
        match opened_lid_does(darkened_while_held || wishes.lid_due, wishes.alone) {
            OpenedLid::ScreenOn => screen(SCREEN_ON).await,
            OpenedLid::Nothing => {}
        }
    }

    pub(super) async fn lid_shut(&mut self) {
        if !self.acting() {
            return;
        }
        let Some(wishes) = self.wishes().await else {
            return;
        };
        let around = Around {
            others_lit: self.in_effect().lights_a_screen_besides_the_panel(),
            with_others: self.choices().lid,
            alone: wishes.alone,
            kept_awake: wishes.lid_held,
        };
        match shut_lid_does(around) {
            ShutLid::OthersCarryOn => {}
            ShutLid::KeptAwake => {
                self.locked().await;
                screen(SCREEN_OFF).await;
                self.darkened_while_held = true;
                let told = self.ctx.hub.ask("power.lid_shut_held", json!({})).await;
                if !matches!(told, Ok(Ok(_))) {
                    log::info!("arrangement: power didn't take the held shut lid; sleeping");
                    self.slept();
                }
            }
            ShutLid::Sleep => self.slept(),
            ShutLid::LockAndDark => {
                self.locked().await;
                screen(SCREEN_OFF).await;
            }
            ShutLid::Dark => screen(SCREEN_OFF).await,
        }
    }

    fn reaches_the_session(&self) -> bool {
        if self.ctx.reaches_the_session() {
            return true;
        }
        log::info!("arrangement: a dev or test core leaves locking and sleeping to the live one");
        false
    }

    async fn locked(&self) {
        if !self.reaches_the_session() {
            return;
        }
        let status = AsyncCommand::new(LOGINCTL).arg(LOCK_SESSION).status().await;
        match status {
            Ok(status) if status.success() => {}
            Ok(status) => log::warn!("arrangement: {LOGINCTL} {LOCK_SESSION}: {status}"),
            Err(error) => log::warn!("arrangement: {LOGINCTL} {LOCK_SESSION}: {error}"),
        }
    }

    fn slept(&self) {
        if !self.reaches_the_session() {
            return;
        }
        machine_sleeps("arrangement");
    }
}
