use std::collections::HashMap;
use std::mem;
use std::path::PathBuf;

use serde_json::Value;
use smoothie_ext::util::inotify::Watch;
use smoothie_ext::util::now_s;

use super::Watcher;
use super::files;
use super::jump::{ACTIVE_TOPIC, CLIENTS_TOPIC};
use super::popup;
use super::popup::Spell;
use super::remotes::RemoteTail;
use super::session::Session;
use super::session::Status;
use super::view;

impl Watcher {
    pub(super) async fn publish(&mut self) {
        let list = mem::take(&mut self.list);
        let projects = self.paths.projects.clone();
        let mut titles = mem::take(&mut self.titles);
        let remote_tails: Vec<Option<RemoteTail>> = list
            .iter()
            .map(|s| self.remotes.tail(&s.host, &s.id))
            .collect();
        let read = tokio::task::spawn_blocking(move || {
            let tails: Vec<files::Tail> = list
                .iter()
                .zip(&remote_tails)
                .map(|(s, remote)| titles.describe(&projects, s, remote.as_ref()))
                .collect();
            let transcripts: Vec<Option<PathBuf>> = list
                .iter()
                .map(|s| files::transcript(&projects, s).filter(|_| s.host.is_empty()))
                .collect();
            (list, titles, tails, transcripts)
        })
        .await;
        let Ok((list, titles, tails, transcripts)) = read else {
            return;
        };
        self.list = list;
        self.titles = titles;
        let shown: Vec<view::Shown> = self
            .list
            .iter()
            .zip(tails)
            .map(|(session, tail)| view::Shown {
                session,
                title: tail.title,
                prompt: tail.prompt,
                doing: tail.doing,
            })
            .collect();
        let unnoticed = self.unnoticed(&shown);
        let now = now_s();
        self.core.publish(
            "sessions",
            Value::Array(view::rows(&shown, now, &self.vscode_icons)),
        );
        let mut summary = view::summary(&shown, now, self.needed_you, self.questions);
        summary["lid_awake"] = self.awake.lid_awake().into();
        self.core.publish("summary", summary);
        let working_transcripts: Vec<PathBuf> = if self.shown {
            self.list
                .iter()
                .zip(transcripts)
                .filter(|(session, _)| session.status != Status::Idle)
                .filter_map(|(_, path)| path)
                .collect()
        } else {
            Vec::new()
        };
        self.follow(working_transcripts);
        self.notice_asks(&unnoticed);
    }

    pub(super) fn notice_asks(&mut self, unnoticed: &[(Session, String)]) {
        let views = if unnoticed.is_empty() {
            HashMap::new()
        } else {
            let active = self.core_topics.get(ACTIVE_TOPIC).unwrap_or(&Value::Null);
            let clients = self.core_topics.get(CLIENTS_TOPIC).unwrap_or(&Value::Null);
            popup::views_of(unnoticed, active, clients, &self.paths.home)
        };
        self.popup.notice(&self.list, &views, self.panel_open);
        self.publish_popup();
    }

    pub(super) fn unnoticed(&self, shown: &[view::Shown]) -> Vec<(Session, String)> {
        if self.panel_open {
            return Vec::new();
        }
        let fresh: Vec<Spell> = self
            .popup
            .unnoticed(&self.list)
            .into_iter()
            .map(Spell::of)
            .collect();
        shown
            .iter()
            .filter(|x| fresh.contains(&Spell::of(x.session)))
            .map(|x| (x.session.clone(), x.title.clone()))
            .collect()
    }

    pub(super) fn follow(&mut self, wanted: Vec<PathBuf>) {
        let watches = &self.transcript_watches;
        self.followed.retain(|path, wd| {
            let keep = wanted.contains(path);
            if !keep {
                watches.remove(*wd);
            }
            keep
        });
        for path in wanted {
            if self.followed.contains_key(&path) {
                continue;
            }
            if let Ok(wd) = self
                .transcript_watches
                .add(&path, Watch::MODIFY | Watch::CLOSE_WRITE)
            {
                self.followed.insert(path, wd);
            }
        }
    }
}
