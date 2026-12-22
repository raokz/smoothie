use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::Serving;
use crate::mailbox::{Cmd, CmdError};
use crate::modules::files::Done;
use crate::modules::files::commands;
use crate::modules::files::renaming::{FactCache, Preview, ROWS_FAMILY, Rule, STATE_FAMILY};
use crate::util::jobs::StopOnDrop;

const UNFOLLOWED_KEPT_FOR: Duration = Duration::from_mins(1);

#[derive(Default)]
pub(super) struct Renaming {
    rows_followed: bool,
    state_followed: bool,
    asked: Option<Asked>,
    asked_at: Option<Instant>,
    facts: Arc<FactCache>,
    work: Option<StopOnDrop>,
}

struct Asked {
    paths: Vec<PathBuf>,
    rule: Rule,
}

impl Renaming {
    #[must_use]
    pub(super) fn followed(&self) -> bool {
        self.rows_followed || self.state_followed
    }

    fn stale(&self, now: Instant) -> bool {
        !self.followed()
            && self
                .asked_at
                .is_none_or(|at| now.duration_since(at) >= UNFOLLOWED_KEPT_FOR)
    }

    fn set_followed(&mut self, family: &str, followed: bool) {
        if family == ROWS_FAMILY {
            self.rows_followed = followed;
        } else {
            self.state_followed = followed;
        }
    }
}

#[must_use]
pub(super) fn is_renaming(family: &str) -> bool {
    family == ROWS_FAMILY || family == STATE_FAMILY
}

impl Serving {
    pub(super) async fn follow_renaming(&mut self, family: &str, id: &str) {
        self.drop_stale_renamings(id, Instant::now());
        let renaming = self.renamings.entry(id.to_owned()).or_default();
        renaming.set_followed(family, true);
        if renaming.work.is_none() {
            self.start_renaming(id).await;
        }
    }

    pub(super) fn leave_renaming(&mut self, family: &str, id: &str) {
        let Some(renaming) = self.renamings.get_mut(id) else {
            return;
        };
        renaming.set_followed(family, false);
        if !renaming.followed() {
            self.renamings.remove(id);
            self.shown_plans.forget(id);
        }
    }

    fn drop_stale_renamings(&mut self, keep: &str, now: Instant) {
        let stale: Vec<String> = self
            .renamings
            .iter()
            .filter(|(other, renaming)| *other != keep && renaming.stale(now))
            .map(|(other, _)| other.clone())
            .collect();
        for other in stale {
            self.renamings.remove(&other);
            self.shown_plans.forget(&other);
        }
    }

    pub(super) async fn set_renaming(&mut self, cmd: Cmd) {
        let Cmd { args, reply, .. } = cmd;
        let (id, asked) = match asked_renaming(&args) {
            Ok(asked) => asked,
            Err(error) => return reply.err(error),
        };
        let now = Instant::now();
        self.drop_stale_renamings(&id, now);
        let renaming = self.renamings.entry(id.clone()).or_default();
        renaming.asked = Some(asked);
        renaming.asked_at = Some(now);
        renaming.work = None;
        if renaming.followed() {
            self.start_renaming(&id).await;
        }
        reply.ok(json!({}));
    }

    async fn start_renaming(&mut self, id: &str) {
        let mime = self.mime().await;
        let hub = self.ctx.hub.clone();
        let Some(renaming) = self.renamings.get_mut(id) else {
            return;
        };
        let Some(asked) = &renaming.asked else {
            return;
        };
        let preview = Preview {
            id: id.to_owned(),
            paths: asked.paths.clone(),
            rule: asked.rule.clone(),
            mime,
            facts: Arc::clone(&renaming.facts),
            hub,
            revision: self.shown_plans.next_revision(),
            plans: self.shown_plans.clone(),
        };
        preview.show_waiting();
        let mut owner = StopOnDrop::default();
        let stop = owner.flag();
        owner.owns(self.jobs.spawn_blocking(move || {
            preview.run(&stop);
            Done::Finished
        }));
        renaming.work = Some(owner);
    }
}

fn asked_renaming(args: &Value) -> Result<(String, Asked), CmdError> {
    let id = crate::args::text(args, "id")?;
    if id.is_empty() {
        return Err(CmdError::bad_request("id: not empty".into()));
    }
    let asked = Asked {
        paths: commands::entries(args, "paths")?,
        rule: Rule::from_args(args)?,
    };
    Ok((id.to_owned(), asked))
}
