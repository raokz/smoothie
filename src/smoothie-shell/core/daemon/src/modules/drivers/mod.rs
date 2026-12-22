mod attached;
mod catalog;
mod catalog_devices;
mod choice;
mod configured_repos;
mod devices;
mod facts;
mod file_stamp;
mod firmware_gaps;
mod installed;
mod kernel_packages;
mod machine;
mod microcode;
mod notice;
mod nvidia;
mod offer_notes;
mod online;
mod out_of_tree;
mod page;
mod pci_function;
mod places;
mod repo_packages;
mod settling;
#[cfg(test)]
mod tests;
mod trial_file;
mod watches;

use std::collections::HashSet;
use std::future;

use serde_json::{Value, json};
use smoothie_core_proto::Kind;
use tokio::sync::mpsc;
use tokio::task::{JoinError, JoinHandle};

use crate::args;
use crate::mailbox::{Cmd, CmdError};
use crate::module::{BoxFuture, Ctx, Module};
use crate::util::jobs::StopOnDrop;
use facts::{Facts, Kept};
use offer_notes::OfferNotes;
use places::Places;
use trial_file::TrialState;
use watches::{Watched, Watches};

const PAGE: &str = "drivers";
const TRIAL_TOPIC: &str = "drivers.trial";
const KEEP_UNIT: &str = "smoothie-drivers-keep.service";
const SETTINGS_PAGE: &str = "drivers";

pub struct Drivers;

impl Module for Drivers {
    fn id(&self) -> &'static str {
        "drivers"
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        vec![
            (PAGE.into(), Kind::State),
            (TRIAL_TOPIC.into(), Kind::State),
        ]
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(async move {
            let places = Places::from_env();
            let mut watches = Watches::open(&places)?;
            let mut followed = ctx
                .hub
                .subscribed(PAGE)
                .expect("the module declares its topics before it runs");
            let mut trial = TrialNotice::default();
            trial.publish(&ctx, &places).await;
            let mut page_state = Page::default();
            page_state.follow(*followed.borrow_and_update());
            let mut offer_notes = OfferNotes::default();
            loop {
                tokio::select! {
                    changed = followed.changed() => {
                        changed?;
                        page_state.follow(*followed.borrow_and_update());
                    }
                    watched = watches.next() => {
                        let watched = watched?;
                        if watched == Watched::Trial {
                            trial.publish(&ctx, &places).await;
                        }
                        page_state.read_again();
                        offer_notes.want_after(watched);
                    }
                    Some(online) = page_state.online_reports.recv() => {
                        page_state.online_now(online);
                    }
                    () = future::ready(()), if page_state.due && page_state.reading.is_none() => {
                        page_state.start_reading(&places);
                    }
                    read = finished(page_state.reading.as_mut()) => page_state.read(&ctx, read),
                    () = future::ready(()), if offer_notes.ready_to_look() => {
                        offer_notes.start_looking(&ctx, &places, page_state.kept.clone());
                    }
                    looked = finished(offer_notes.looking.as_mut()) => {
                        if let Some(kept) = offer_notes.looked(looked) {
                            page_state.kept = kept;
                        }
                    }
                    cmd = ctx.cmd() => answer(&ctx, &places, cmd),
                }
            }
        })
    }
}

struct Page {
    followed: bool,
    kept: Kept,
    online: bool,
    online_task: Option<StopOnDrop>,
    online_sender: mpsc::UnboundedSender<bool>,
    online_reports: mpsc::UnboundedReceiver<bool>,
    missing_firmware: Option<HashSet<String>>,
    reading: Option<JoinHandle<Facts>>,
    due: bool,
}

impl Default for Page {
    fn default() -> Page {
        let (online_sender, online_reports) = mpsc::unbounded_channel();
        Page {
            followed: false,
            kept: Kept::default(),
            online: true,
            online_task: None,
            online_sender,
            online_reports,
            missing_firmware: None,
            reading: None,
            due: false,
        }
    }
}

impl Page {
    fn follow(&mut self, followed: bool) {
        self.followed = followed;
        self.online_task = None;
        self.missing_firmware = None;
        self.due = followed;
        if !followed {
            return;
        }
        let mut online_task = StopOnDrop::default();
        let reporting = tokio::spawn(online::report_online(self.online_sender.clone()));
        online_task.owns(reporting.abort_handle());
        self.online_task = Some(online_task);
    }

    fn read_again(&mut self) {
        self.due = self.followed;
    }

    fn online_now(&mut self, online: bool) {
        if self.followed && online != self.online {
            self.online = online;
            self.read_again();
        }
    }

    fn start_reading(&mut self, places: &Places) {
        self.due = false;
        let places = places.clone();
        let online = self.online;
        let firmware = self.missing_firmware.clone();
        let kept = self.kept.clone();
        self.reading = Some(tokio::task::spawn_blocking(move || {
            let firmware = firmware.unwrap_or_else(firmware_gaps::devices_missing_firmware);
            Facts::read(&places, online, firmware, kept)
        }));
    }

    fn read(&mut self, ctx: &Ctx, read: Result<Facts, JoinError>) {
        self.reading = None;
        let facts = match read {
            Ok(facts) => facts,
            Err(error) => return log::warn!("drivers: reading the machine: {error}"),
        };
        if !self.followed {
            return;
        }
        self.missing_firmware = Some(facts.missing_firmware.clone());
        self.kept = facts.kept();
        ctx.state(PAGE, page::page(&facts));
    }
}

#[derive(Default)]
struct TrialNotice {
    posted_for: Option<i64>,
}

impl TrialNotice {
    async fn publish(&mut self, ctx: &Ctx, places: &Places) {
        let places = places.clone();
        let read = tokio::task::spawn_blocking(move || trial_with_binding(&places)).await;
        let (state, bound) = match read {
            Ok(read) => read,
            Err(error) => return log::warn!("drivers: reading the trial: {error}"),
        };
        ctx.state(TRIAL_TOPIC, state.to_json(bound));
        match &state.trial {
            Some(trial) if self.posted_for != Some(trial.started) => {
                self.posted_for = Some(trial.started);
                if !ctx
                    .hub
                    .tell("notify", "notify.post", notice::trial_note(bound))
                {
                    log::warn!("drivers: a driver trial waits, and notify isn't running");
                }
            }
            None if self.posted_for.take().is_some() => {
                ctx.hub
                    .tell("notify", "notify.withdraw", json!({"key": notice::KEY}));
            }
            Some(_) | None => {}
        }
    }
}

fn trial_with_binding(places: &Places) -> (TrialState, bool) {
    let state = TrialState::read(&places.state_folder());
    let bound = state.bound(|address| pci_function::driver_of(&places.system("/"), address));
    (state, bound)
}

fn answer(ctx: &Ctx, places: &Places, cmd: Cmd) {
    match cmd.verb.as_str() {
        "drivers.plan" => plan(ctx, places, cmd),
        "drivers.keep" => keep(ctx, places, cmd),
        notice::ANSWERED => note_answered(ctx, places, cmd),
        _ => {
            let error = CmdError::unknown(format!("no command {}", cmd.verb));
            cmd.reply.err(error);
        }
    }
}

fn plan(ctx: &Ctx, places: &Places, cmd: Cmd) {
    let wanted = match WantedChoice::of(&cmd.args) {
        Ok(wanted) => wanted,
        Err(error) => return cmd.reply.err(error),
    };
    let places = places.clone();
    let hub = ctx.hub.clone();
    ctx.spawn(async move {
        let chosen = tokio::task::spawn_blocking(move || {
            let facts = Facts::read(&places, true, HashSet::new(), Kept::default());
            page::chosen(&facts, &wanted.device, &wanted.choice)
        })
        .await;
        let request = match chosen {
            Ok(Some(choice)) => plan_request(&choice),
            Ok(None) => Err(CmdError::not_found("no such device or choice".to_string())),
            Err(error) => Err(CmdError::new("failed", error.to_string())),
        };
        match request {
            Ok(args) => hub.forward(
                "store",
                Cmd {
                    verb: "store.plan".to_string(),
                    args,
                    ..cmd
                },
            ),
            Err(error) => cmd.reply.err(error),
        }
    });
}

struct WantedChoice {
    device: String,
    choice: String,
}

impl WantedChoice {
    fn of(request: &Value) -> Result<WantedChoice, CmdError> {
        Ok(WantedChoice {
            device: args::filled_text(request, "device")?.to_string(),
            choice: args::filled_text(request, "choice")?.to_string(),
        })
    }
}

fn plan_request(choice: &choice::Choice) -> Result<Value, CmdError> {
    if let Some(why) = choice.unavailable {
        return Err(CmdError::new("refused", why.to_string()));
    }
    let Some(change) = &choice.change else {
        return Err(CmdError::bad_request(format!(
            "{} needs no change",
            choice.label
        )));
    };
    Ok(change.plan_request(&choice.title))
}

fn keep(ctx: &Ctx, places: &Places, cmd: Cmd) {
    if let Err(error) = ctx.acting() {
        return cmd.reply.err(error);
    }
    let places = places.clone();
    ctx.spawn(async move {
        cmd.reply.send(kept(places).await);
    });
}

async fn kept(places: Places) -> Result<Value, CmdError> {
    let (state, bound) = tokio::task::spawn_blocking(move || trial_with_binding(&places))
        .await
        .map_err(|error| CmdError::new("failed", error.to_string()))?;
    if state.trial.is_none() {
        return Err(CmdError::not_found("no driver is being tried".to_string()));
    }
    if !bound {
        return Err(CmdError::new(
            "refused",
            "the driver being tried didn't start".to_string(),
        ));
    }
    let out = tokio::process::Command::new("systemctl")
        .args(["start", "--no-ask-password", KEEP_UNIT])
        .output()
        .await
        .map_err(|error| CmdError::new("failed", error.to_string()))?;
    if out.status.success() {
        return Ok(json!({}));
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(CmdError::new("failed", said.trim().to_string()))
}

fn note_answered(ctx: &Ctx, places: &Places, cmd: Cmd) {
    match notice::answer(&cmd.args) {
        Some(notice::KEEP) => keep(ctx, places, cmd),
        Some(notice::GO_BACK | notice::BODY_CLICK | notice::OPEN) => {
            ctx.hub
                .tell("settings", "settings.open", json!({"page": SETTINGS_PAGE}));
            cmd.reply.send(Ok(json!({})));
        }
        _ => cmd.reply.err(CmdError::bad_request(
            "key: keep, back, default or open".to_string(),
        )),
    }
}

async fn finished<T>(task: Option<&mut JoinHandle<T>>) -> Result<T, JoinError> {
    match task {
        Some(task) => task.await,
        None => future::pending().await,
    }
}
