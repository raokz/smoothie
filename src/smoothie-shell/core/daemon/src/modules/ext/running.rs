use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, oneshot};
use tokio::task::{self, AbortHandle, JoinError, JoinSet};
use tokio::time;

use crate::hooks::Hooks;
use crate::mailbox::{CAPACITY, Cmd, CmdError};
use crate::module::Ctx;
use crate::modules::theme::settings_file::SettingsError;

use super::link::{self, Link};
use super::manifest::{self, Manifest};
use super::off_list::OffList;
use super::topic;
use super::{SWITCH, TOPIC};

const CLOSE_WITHIN: Duration = Duration::from_secs(2);

pub(super) struct Running {
    ctx: Ctx,
    hooks: Hooks,
    installed: Vec<Arc<Manifest>>,
    off: OffList,
    settings: PathBuf,
    links: JoinSet<()>,
    linked: BTreeMap<String, Linked>,
}

struct Linked {
    sender: mpsc::Sender<Cmd>,
    task: AbortHandle,
}

pub(super) struct Removed {
    pub ids: Vec<String>,
    pub done: oneshot::Sender<()>,
}

impl Running {
    #[must_use]
    pub(super) fn new(
        ctx: Ctx,
        hooks: Hooks,
        installed: Vec<Arc<Manifest>>,
        settings: PathBuf,
    ) -> Running {
        Running {
            off: OffList::read(&settings),
            ctx,
            hooks,
            installed,
            settings,
            links: JoinSet::new(),
            linked: BTreeMap::new(),
        }
    }

    pub(super) fn publish(&self) {
        self.ctx
            .state(TOPIC, topic::shown(&self.installed, &self.off));
    }

    pub(super) async fn serve(
        mut self,
        mut removals: mpsc::Receiver<Removed>,
    ) -> anyhow::Result<()> {
        let on: Vec<Arc<Manifest>> = self
            .installed
            .iter()
            .filter(|manifest| !self.off.is_off(&manifest.id))
            .cloned()
            .collect();
        for manifest in on {
            self.link(manifest);
        }
        loop {
            tokio::select! {
                cmd = self.ctx.cmd() => self.answer(cmd).await,
                Some(removed) = removals.recv() => self.unlink_removed(removed).await,
                Some(ended) = self.links.join_next(), if !self.links.is_empty() => log_link_end(ended),
            }
        }
    }

    fn link(&mut self, manifest: Arc<Manifest>) {
        let (sender, commands) = mpsc::channel(CAPACITY);
        let id = manifest.id.clone();
        let task = self.links.spawn(
            Link {
                ctx: self.ctx.clone(),
                hooks: self.hooks.clone(),
                manifest,
                commands,
            }
            .run(),
        );
        self.linked.insert(id, Linked { sender, task });
    }

    async fn unlink(&mut self, id: &str) {
        let Some(Linked { sender, task }) = self.linked.remove(id) else {
            return;
        };
        drop(sender);
        if task.is_finished() {
            return;
        }
        if time::timeout(CLOSE_WITHIN, self.ended(task.id()))
            .await
            .is_err()
        {
            log::warn!("extension {id} didn't stop within {CLOSE_WITHIN:?}: its link is cut");
            task.abort();
            self.ended(task.id()).await;
        }
    }

    async fn ended(&mut self, task: task::Id) {
        while let Some(ended) = self.links.join_next_with_id().await {
            let ended_id = match &ended {
                Ok((ended_id, ())) => *ended_id,
                Err(error) => error.id(),
            };
            log_link_end(ended.map(drop));
            if ended_id == task {
                return;
            }
        }
    }

    async fn unlink_removed(&mut self, removed: Removed) {
        for id in &removed.ids {
            self.unlink(id).await;
            if self.ctx.reaches_the_session() {
                link::stop_units(id).await;
            }
        }
        removed.done.send(()).ok();
    }

    async fn answer(&mut self, cmd: Cmd) {
        if cmd.verb == SWITCH {
            let switched = self.switch(&cmd.args).await;
            return cmd.reply.send(switched);
        }
        self.route(cmd);
    }

    async fn switch(&mut self, args: &Value) -> Result<Value, CmdError> {
        let (id, on) = switch_args(args)?;
        let manifest = self
            .installed
            .iter()
            .find(|manifest| manifest.id == id)
            .cloned()
            .ok_or_else(|| CmdError::bad_request(format!("no extension {id} is installed")))?;
        if self.off.is_off(id) != on {
            return Ok(json!({ "on": on }));
        }
        let mut after = self.off.clone();
        after.set(id, on);
        after
            .write(&self.settings)
            .map_err(|error| not_written(&error))?;
        self.off = after;
        if on {
            self.link(manifest);
        } else {
            self.unlink(id).await;
            if self.ctx.reaches_the_session() {
                link::stop_units(id).await;
            }
        }
        self.publish();
        Ok(json!({ "on": on }))
    }

    fn route(&self, cmd: Cmd) {
        let Some((id, verb)) = cmd
            .verb
            .strip_prefix(manifest::EXTENSION_NAMESPACE)
            .and_then(|rest| rest.split_once('.'))
        else {
            let error = CmdError::unknown(format!("no command {}", cmd.verb));
            return cmd.reply.err(error);
        };
        let Some(manifest) = self.installed.iter().find(|manifest| manifest.id == id) else {
            let error = CmdError::unknown(format!("no extension {id} is installed"));
            return cmd.reply.err(error);
        };
        if !manifest.commands.contains(verb) {
            let error = CmdError::unknown(format!("{} has no command {verb}", manifest.name));
            return cmd.reply.err(error);
        }
        let Some(Linked { sender, .. }) = self.linked.get(id) else {
            let error = CmdError::unavailable(format!("{} is off", manifest.name));
            return cmd.reply.err(error);
        };
        match sender.try_send(cmd) {
            Ok(()) => {}
            Err(TrySendError::Full(cmd)) => cmd.reply.err(CmdError::new(
                "busy",
                format!("{} has {CAPACITY} commands waiting", manifest.name),
            )),
            Err(TrySendError::Closed(cmd)) => cmd
                .reply
                .err(CmdError::unavailable(format!("{} stopped", manifest.name))),
        }
    }
}

fn switch_args(args: &Value) -> Result<(&str, bool), CmdError> {
    let id = args.get("id").and_then(Value::as_str);
    let on = args.get("on").and_then(Value::as_bool);
    let (Some(id), Some(on)) = (id, on) else {
        return Err(CmdError::bad_request(
            "id: an installed extension, and on: true or false".into(),
        ));
    };
    Ok((id, on))
}

fn not_written(error: &SettingsError) -> CmdError {
    CmdError::new("failed", error.to_string())
}

fn log_link_end(ended: Result<(), JoinError>) {
    if let Some(error) = ended.err().filter(JoinError::is_panic) {
        log::warn!("an extension's link panicked: {error}");
    }
}
