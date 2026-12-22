mod backend;
mod firmware_naming;
mod firmware_waiting;
mod update_note;
mod window_gate;

use std::collections::BTreeMap;
use std::fs;
use std::os::fd::AsFd;
use std::path::Path;

use serde_json::{Value, json};
use smoothie_core_proto::Kind;
use tokio::sync::watch;

use crate::mailbox::{Cmd, CmdError};
use crate::module::{BoxFuture, Ctx, Module};
use crate::modules::settings::watched::{self, Watched};
use crate::util::peer_pidfd::{self, KernelSupport};
use crate::util::pidfd_pid;
use backend::Backend;
use firmware_waiting::WaitingMirror;
use window_gate::{Refusal, Sender};

const APP: &str = "store";
const APP_ID: &str = "com.smoothielinux.store";
const NAME: &str = "Store";
const DESKTOP_ID: &str = "com.smoothielinux.store.desktop";
const LOCK_FILE: &str = "store.pid";
const STATE: &str = "store";
const EVENTS: &str = "store.events";
const PAGE: &str = "store.page";
const RAISE: &str = "store.raise";
const CLOSE: &str = "store.close";
const JOB: &str = "store.job";
const RUN: &str = "run";
const CANCEL: &str = "cancel";
const ACTING_VERBS: [&str; 2] = [RUN, CANCEL];
const CLIENT_OPS: [&str; 9] = [
    "catalog",
    "query",
    "shot",
    "plan",
    "script",
    "news_read",
    RUN,
    CANCEL,
    "dismiss",
];

pub struct Store;

impl Module for Store {
    fn id(&self) -> &'static str {
        "store"
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        [
            (STATE, Kind::State),
            (EVENTS, Kind::Events),
            (PAGE, Kind::State),
            ("store.categories", Kind::State),
            ("store.today", Kind::State),
            ("store.recent", Kind::List),
            ("store.extensions", Kind::List),
            ("store.category/*", Kind::List),
            ("store.results", Kind::State),
            ("store.app/*", Kind::State),
            ("store.installed", Kind::State),
            ("store.installed.rows", Kind::List),
            ("store.installed.system", Kind::List),
            ("store.installed.firmware", Kind::List),
            (firmware_waiting::TOPIC, Kind::State),
            (JOB, Kind::State),
        ]
        .into_iter()
        .map(|(name, kind)| (name.to_string(), kind))
        .collect()
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(async move {
            let job_follow = ctx
                .hub
                .subscribed(JOB)
                .expect("the module declares its topics before it runs");
            let peer_pidfds = peer_pidfd::kernel_support();
            if peer_pidfds == KernelSupport::TooOld {
                log::warn!(
                    "store: this kernel has no SO_PEERPIDFD (Linux 6.5), so no firmware update \
                     can be started from the Store"
                );
            }
            let mut store = Process {
                window: None,
                backend: None,
                open_families: BTreeMap::new(),
                job_follow,
                firmware_waiting: WaitingMirror::started(&ctx).await,
                opens: 0,
                peer_pidfds,
            };
            store.keep_backend_while_wanted(&ctx);
            loop {
                tokio::select! {
                    ended = window_ended(&mut store.window), if store.window.is_some() => {
                        log::info!("store ended: {ended}");
                        store.window = None;
                        store.keep_backend_while_wanted(&ctx);
                    }
                    changed = store.job_follow.changed() => {
                        changed?;
                        store.keep_backend_while_wanted(&ctx);
                    }
                    ended = backend_ended(&mut store.backend), if store.backend.is_some() => {
                        store.backend = None;
                        backend::mark_failed(&ctx, &ended);
                    }
                    seen = store.firmware_waiting.next() => {
                        store.firmware_waiting.mirror(&ctx, seen?).await;
                    }
                    cmd = ctx.cmd() => store.handle(&ctx, cmd),
                }
            }
        })
    }
}

struct Process {
    window: Option<Watched>,
    backend: Option<Backend>,
    open_families: BTreeMap<String, Value>,
    job_follow: watch::Receiver<bool>,
    firmware_waiting: WaitingMirror,
    opens: u64,
    peer_pidfds: KernelSupport,
}

#[derive(Clone, Copy)]
enum Wanted {
    Open,
    Close,
    Toggle,
}

async fn window_ended(window: &mut Option<Watched>) -> String {
    match window {
        Some(window) => window.ended().await,
        None => std::future::pending().await,
    }
}

async fn backend_ended(backend: &mut Option<Backend>) -> String {
    match backend {
        Some(backend) => backend.ended().await,
        None => std::future::pending().await,
    }
}

impl Process {
    fn window_running(&mut self, ctx: &Ctx) -> bool {
        if self.window.as_mut().is_some_and(|window| !window.alive()) {
            self.window = None;
        }
        if self.window.is_none() {
            self.window = Watched::adopted(&watched::lock_path(ctx, LOCK_FILE));
        }
        self.window.is_some()
    }

    fn keep_backend_while_wanted(&mut self, ctx: &Ctx) {
        let window = self.window_running(ctx);
        if !window && !*self.job_follow.borrow_and_update() {
            self.close_backend();
            return;
        }
        if self.backend.is_none() {
            match Backend::started(ctx, &self.open_families) {
                Ok(backend) => self.backend = Some(backend),
                Err(error) => return backend::mark_failed(ctx, &error.to_string()),
            }
        }
        if window && let Some(backend) = &mut self.backend {
            backend.show_catalog(ctx);
        }
    }

    fn close_backend(&mut self) {
        if let Some(backend) = self.backend.take() {
            backend.close();
        }
    }

    fn handle(&mut self, ctx: &Ctx, cmd: Cmd) {
        let wanted = match cmd.verb.as_str() {
            "store.open" => Wanted::Open,
            "store.close" => Wanted::Close,
            "store.toggle" => Wanted::Toggle,
            update_note::WAITING => return update_note::post(ctx, cmd),
            update_note::DONE => return update_note::withdraw(ctx, cmd),
            update_note::ANSWERED => return self.update_wanted(ctx, cmd),
            "store.page_taken" => return self.page_taken(ctx, cmd),
            "topic.open" => return self.family_opened(ctx, &cmd.args),
            "topic.close" => return self.family_closed(ctx, &cmd.args),
            _ => return self.ask_backend(ctx, cmd),
        };
        if !matches!(wanted, Wanted::Close) {
            self.name_page(ctx, &cmd.args);
        }
        self.answer_with_window(ctx, wanted, cmd);
    }

    fn update_wanted(&mut self, ctx: &Ctx, cmd: Cmd) {
        self.name_page(ctx, &json!({ "page": update_note::PAGE }));
        self.answer_with_window(ctx, Wanted::Open, cmd);
    }

    fn answer_with_window(&mut self, ctx: &Ctx, wanted: Wanted, cmd: Cmd) {
        let answer = self.window_wanted(ctx, wanted);
        self.keep_backend_while_wanted(ctx);
        cmd.reply.send(answer.map(|()| json!({})));
    }

    fn name_page(&mut self, ctx: &Ctx, args: &Value) {
        self.opens += 1;
        let page = args.get("page").and_then(Value::as_str).unwrap_or_default();
        ctx.state(PAGE, json!({ "page": page, "opens": self.opens }));
    }

    fn page_taken(&self, ctx: &Ctx, cmd: Cmd) {
        if cmd.args.get("opens").and_then(Value::as_u64) == Some(self.opens) {
            ctx.state(PAGE, json!({ "page": "", "opens": self.opens }));
        }
        cmd.reply.send(Ok(json!({})));
    }

    fn window_wanted(&mut self, ctx: &Ctx, wanted: Wanted) -> Result<(), CmdError> {
        let running = self.window_running(ctx);
        let event = match (wanted, running) {
            (Wanted::Close, false) => return Ok(()),
            (Wanted::Open | Wanted::Toggle, false) => {
                self.window = Some(Watched::started(ctx, APP, DESKTOP_ID, None)?);
                return Ok(());
            }
            (Wanted::Close, true) => CLOSE,
            (Wanted::Toggle, true) if watched::is_focused(ctx, APP_ID) => CLOSE,
            (Wanted::Open | Wanted::Toggle, true) => RAISE,
        };
        ctx.event(EVENTS, event, json!({}));
        Ok(())
    }

    fn family_opened(&mut self, ctx: &Ctx, args: &Value) {
        let Some(topic) = args.get("topic").and_then(Value::as_str) else {
            return;
        };
        let family_args = args.get("args").cloned().unwrap_or_default();
        if let Some(backend) = &self.backend {
            backend.open(ctx, topic, &family_args);
        }
        self.open_families.insert(topic.to_string(), family_args);
    }

    fn family_closed(&mut self, ctx: &Ctx, args: &Value) {
        let Some(topic) = args.get("topic").and_then(Value::as_str) else {
            return;
        };
        self.open_families.remove(topic);
        if let Some(backend) = &self.backend {
            backend.close_family(ctx, topic);
        }
    }

    fn ask_backend(&mut self, ctx: &Ctx, cmd: Cmd) {
        let op = cmd.verb.strip_prefix("store.").map(str::to_string);
        let Some(op) = op.filter(|op| CLIENT_OPS.contains(&op.as_str())) else {
            let error = CmdError::unknown(format!("no command {}", cmd.verb));
            return cmd.reply.err(error);
        };
        if ACTING_VERBS.contains(&op.as_str())
            && let Err(refusal) = ctx.acting()
        {
            return cmd.reply.err(refusal);
        }
        let from_the_window = op == RUN && window_gate::needs_the_window(&cmd.args);
        if from_the_window && let Err(refusal) = self.sent_by_the_window(ctx, &cmd) {
            return cmd.reply.err(refusal);
        }
        if self.backend.is_none() {
            self.keep_backend_while_wanted(ctx);
        }
        let Some(backend) = &self.backend else {
            let error = CmdError::unavailable("the Store isn't open".to_string());
            return cmd.reply.err(error);
        };
        if from_the_window {
            backend.run_from_the_window(ctx, cmd);
        } else {
            backend.ask(ctx, &op, cmd);
        }
    }

    fn sent_by_the_window(&mut self, ctx: &Ctx, cmd: &Cmd) -> Result<(), CmdError> {
        if self.peer_pidfds == KernelSupport::TooOld {
            return Err(window_gate::refused(
                Refusal::KernelTooOld,
                &Sender::default(),
            ));
        }
        let window = window_gate::store_window(self.window.as_mut());
        let pidfd = ctx.hub.peer_pidfd(cmd.from.client);
        let sender = window_gate::sender(
            Path::new(pidfd_pid::PROC),
            pidfd.as_deref().map(AsFd::as_fd),
        );
        let program = fs::canonicalize(watched::window_program(ctx.opts.profile)).ok();
        window_gate::verdict(window, &sender, program.as_deref())
            .map_err(|refusal| window_gate::refused(refusal, &sender))
    }
}
