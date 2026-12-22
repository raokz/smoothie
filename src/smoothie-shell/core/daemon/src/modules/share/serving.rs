use std::future;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use smoothie_core_proto::Role;
use tokio::task::JoinSet;
use tokio::time::Instant;

use super::asking_app::{self, Asked, AskingApps};
use super::offer::Offer;
use super::picking::Picking;
use super::screens::Screens;
use super::workspaces::Shown;
use crate::hub::Follower;
use crate::mailbox::{Cmd, CmdError};
use crate::module::Ctx;
use crate::util::desktop::{self, AppIndex};
use crate::util::sleep_until;

pub(super) const PICK: &str = "share.pick";
const PROMPT_KIND: &str = "share";
const OVERVIEW: &str = "hypr.overview";
const SHOWN_TOPICS: [&str; 2] = ["hypr.monitors", "hypr.workspaces"];
const UI_TOPIC: &str = "ui.shown";
const GIVE_UP_AFTER_UI_GONE: Duration = Duration::from_secs(30);

pub(super) struct Serving {
    ctx: Ctx,
    ui: Follower,
    ui_gone_since: Option<Instant>,
    asking_apps: Option<AskingApps>,
    last_asked: Option<Asked>,
    picking: Option<Picking>,
    shown_changes: Option<Follower>,
    callers: JoinSet<u64>,
    picks_begun: u64,
}

impl Serving {
    #[must_use]
    pub(super) fn new(ctx: Ctx) -> Serving {
        let ui = ctx.hub.follow(&[UI_TOPIC]);
        Serving {
            ctx,
            ui,
            ui_gone_since: None,
            asking_apps: None,
            last_asked: None,
            picking: None,
            shown_changes: None,
            callers: JoinSet::new(),
            picks_begun: 0,
        }
    }

    pub(super) async fn run(mut self) -> anyhow::Result<()> {
        self.asking_apps = AskingApps::watch()
            .await
            .inspect_err(|error| log::info!("share: who asks stays unnamed: {error}"))
            .ok();
        loop {
            self.notice_ui();
            let give_up_at = self.give_up_at();
            tokio::select! {
                cmd = self.ctx.cmd() => self.on_cmd(cmd).await,
                Some(Ok(serial)) = self.callers.join_next() => self.caller_left(serial).await,
                () = shown_changed(self.shown_changes.as_mut()) => self.refresh().await,
                asked = next_asked(self.asking_apps.as_mut()) => self.note(asked).await,
                _ = self.ui.changed_topics() => {}
                () = sleep_until(give_up_at) => self.give_up().await,
            }
        }
    }

    fn ui_here(&self) -> bool {
        let shown = self.ctx.hub.get(UI_TOPIC).unwrap_or_default();
        shown["ui"].as_bool().unwrap_or_default()
    }

    fn notice_ui(&mut self) {
        if self.ui_here() {
            self.ui_gone_since = None;
        } else {
            self.ui_gone_since.get_or_insert_with(Instant::now);
        }
    }

    fn give_up_at(&self) -> Option<Instant> {
        let since = self.ui_gone_since?;
        self.picking.as_ref().map(|_| since + GIVE_UP_AFTER_UI_GONE)
    }

    async fn give_up(&mut self) {
        log::warn!("share: no ui to ask with: the share picker was dropped");
        self.finish(Err(CmdError::unavailable("no ui to ask with".into())))
            .await;
    }

    async fn on_cmd(&mut self, cmd: Cmd) {
        match cmd.verb.as_str() {
            "prompt.answer" => self.answer(cmd).await,
            "prompt.cancel" => self.cancel(cmd).await,
            PICK if cmd.from.role != Some(Role::Ctl) => {
                cmd.reply
                    .err(CmdError::denied("only a ctl client asks for this".into()));
            }
            PICK if !cmd.reply.wanted() => {
                cmd.reply
                    .err(CmdError::bad_request("the command needs an id".into()));
            }
            PICK => self.pick(cmd).await,
            verb => cmd
                .reply
                .err(CmdError::unknown(format!("no command {verb}"))),
        }
    }

    async fn pick(&mut self, cmd: Cmd) {
        if self.picking.is_some() {
            return cmd
                .reply
                .err(CmdError::new("busy", "a share is being picked".into()));
        }
        if !self.ui_here() {
            return cmd
                .reply
                .err(CmdError::unavailable("no ui to ask with".into()));
        }
        let offer = match Offer::deserialize(&cmd.args) {
            Ok(offer) if !offer.screens.is_empty() => offer,
            Ok(_) => {
                return cmd
                    .reply
                    .err(CmdError::bad_request("screens: at least one".into()));
            }
            Err(error) => return cmd.reply.err(CmdError::bad_request(error.to_string())),
        };
        let began = Instant::now();
        let shown_changes = self.ctx.hub.follow(&SHOWN_TOPICS);
        let before = Shown::now().await;
        let screens = self.screens_of(&offer).await;
        let asked = self
            .last_asked
            .filter(|asked| asked.names_a_pick_begun(began));
        let requester = match asked {
            Some(asked) => asking_app::asker(asked.pid).await,
            None => None,
        };
        let apps = installed_apps().await;
        let fields = json!({
            "requester": requester,
            "screens": screens.rows(&offer, &apps),
        });
        self.picks_begun += 1;
        let serial = self.picks_begun;
        let gone = cmd.reply.caller_gone();
        self.callers.spawn(async move {
            gone.await;
            serial
        });
        self.shown_changes = Some(shown_changes);
        self.picking = Some(Picking {
            serial,
            row: self.ctx.hub.prompt_add(self.ctx.id, PROMPT_KIND, &fields),
            reply: cmd.reply,
            offer,
            screens,
            before,
            began,
            named: requester.is_some(),
        });
    }

    async fn screens_of(&self, offer: &Offer) -> Screens {
        let mut models = Vec::new();
        for screen in &offer.screens {
            let asked = self.ctx.hub.ask(OVERVIEW, json!({"monitor": screen}));
            if let Ok(Ok(model)) = asked.await {
                models.push(model);
            }
        }
        Screens::of(models)
    }

    async fn answer(&mut self, cmd: Cmd) {
        let Some(picking) = self.owned(&cmd.args) else {
            return cmd.reply.err(not_asking(&cmd.args));
        };
        let size_of = |screen: &str| picking.screens.size_of(screen);
        let target = match picking.offer.chosen(&cmd.args["target"], size_of) {
            Ok(target) => target,
            Err(refused) => return cmd.reply.err(refused),
        };
        self.finish(Ok(json!({"target": target.to_json()}))).await;
        cmd.reply.ok(json!({}));
    }

    async fn cancel(&mut self, cmd: Cmd) {
        if self.owned(&cmd.args).is_none() {
            return cmd.reply.err(not_asking(&cmd.args));
        }
        self.finish(Err(CmdError::canceled("nothing was picked".into())))
            .await;
        cmd.reply.ok(json!({}));
    }

    fn owned(&self, args: &Value) -> Option<&Picking> {
        let row = args["id"].as_str()?;
        self.picking.as_ref().filter(|picking| picking.row == row)
    }

    async fn caller_left(&mut self, serial: u64) {
        if self.picking.as_ref().is_some_and(|p| p.serial == serial) {
            self.finish(Err(CmdError::canceled("the portal stopped asking".into())))
                .await;
        }
    }

    async fn finish(&mut self, answer: Result<Value, CmdError>) {
        let Some(picking) = self.picking.take() else {
            return;
        };
        self.shown_changes = None;
        self.ctx.hub.prompt_remove(&picking.row);
        if let Some(before) = picking.before {
            before.bring_back().await;
        }
        picking.reply.send(answer);
    }

    async fn refresh(&mut self) {
        let Some(offer) = self.picking.as_ref().map(|picking| picking.offer.clone()) else {
            return;
        };
        let screens = self.screens_of(&offer).await;
        let apps = installed_apps().await;
        let rows = screens.rows(&offer, &apps);
        if let Some(picking) = self.picking.as_mut() {
            self.ctx
                .hub
                .prompt_update(&picking.row, &json!({"screens": rows}));
            picking.screens = screens;
        }
    }

    async fn note(&mut self, asked: Option<Asked>) {
        let Some(asked) = asked else {
            self.asking_apps = None;
            return;
        };
        self.last_asked = Some(asked);
        let Some(picking) = self.picking.as_ref() else {
            return;
        };
        if picking.named || !asked.names_a_pick_begun(picking.began) {
            return;
        }
        let requester = asking_app::asker(asked.pid).await;
        if let Some(picking) = self.picking.as_mut().filter(|_| requester.is_some()) {
            picking.named = true;
            self.ctx
                .hub
                .prompt_update(&picking.row, &json!({"requester": requester}));
        }
    }
}

fn not_asking(args: &Value) -> CmdError {
    CmdError::not_found(format!(
        "no prompt {}",
        args["id"].as_str().unwrap_or_default()
    ))
}

async fn installed_apps() -> Arc<AppIndex> {
    tokio::task::spawn_blocking(desktop::installed_apps)
        .await
        .unwrap_or_default()
}

async fn shown_changed(changes: Option<&mut Follower>) {
    match changes {
        Some(changes) => {
            changes.changed_topics().await;
        }
        None => future::pending().await,
    }
}

async fn next_asked(apps: Option<&mut AskingApps>) -> Option<Asked> {
    match apps {
        Some(apps) => apps.next().await,
        None => future::pending().await,
    }
}
