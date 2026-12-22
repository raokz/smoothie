use std::collections::{BTreeSet, HashMap};
use std::io;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use smoothie_core_proto::{Kind, Role};
use smoothie_ext::Answer;
use smoothie_ext::wire::{FromExtension, ToExtension};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinSet;
use tokio::time;

use crate::hooks::{Asked, Hooks};
use crate::hub::{ClientId, Follower, Shown};
use crate::mailbox::{Cmd, CmdError, Reply};
use crate::module::Ctx;
use crate::util::lines::read_line;

use super::manifest::Manifest;
use super::triggers::Triggers;

const KNOWN_CODES: [&str; 10] = [
    "bad_request",
    "unknown",
    "denied",
    "unavailable",
    "not_found",
    "canceled",
    "busy",
    "timeout",
    "internal",
    "failed",
];
const SEND_TIMEOUT: Duration = Duration::from_secs(5);
const KEPT_LINE_BYTES: usize = 64 * 1024;

pub(super) enum Ended {
    Stopped { triggered: bool },
    NotStarted,
    Removed,
}

pub(super) struct Session<'link> {
    ctx: &'link Ctx,
    hooks: &'link Hooks,
    manifest: &'link Manifest,
    client: ClientId,
    reader: BufReader<OwnedReadHalf>,
    line: Vec<u8>,
    writer: OwnedWriteHalf,
    triggered: bool,
    asked: HashMap<u64, Reply>,
    hook_asks: mpsc::UnboundedReceiver<Asked>,
    hooked: HashMap<u64, oneshot::Sender<Answer>>,
    followed: Option<Follower>,
    watched: BTreeSet<String>,
    next_id: u64,
    answering: JoinSet<ToExtension>,
    shown: watch::Receiver<Shown>,
}

impl<'link> Session<'link> {
    pub(super) fn new(
        ctx: &'link Ctx,
        hooks: &'link Hooks,
        manifest: &'link Manifest,
        stream: UnixStream,
    ) -> Self {
        let (reader, writer) = stream.into_split();
        let (client, _) = ctx.hub.add_client(Role::Ctl);
        let (asks, hook_asks) = mpsc::unbounded_channel();
        let (followed, watched) = watch_followed(ctx, client, manifest);
        hooks.hook(&manifest.id, &manifest.hooks, &asks);
        Session {
            ctx,
            hooks,
            manifest,
            client,
            reader: BufReader::new(reader),
            line: Vec::new(),
            writer,
            triggered: false,
            asked: HashMap::new(),
            hook_asks,
            hooked: HashMap::new(),
            followed,
            watched,
            next_id: 1,
            answering: JoinSet::new(),
            shown: ctx.shown(),
        }
    }

    pub(super) async fn run(
        mut self,
        first: Option<Cmd>,
        commands: &mut mpsc::Receiver<Cmd>,
        triggers: &Triggers,
    ) -> Ended {
        let ended = self.relay(first, commands, triggers).await;
        for (_, reply) in self.asked.drain() {
            reply.err(CmdError::unavailable(format!(
                "{} stopped",
                self.manifest.name
            )));
        }
        ended
    }

    async fn relay(
        &mut self,
        first: Option<Cmd>,
        commands: &mut mpsc::Receiver<Cmd>,
        triggers: &Triggers,
    ) -> Ended {
        let shown_now = self.shown.borrow_and_update().clone();
        if self.tell_shown(&shown_now).await.is_err() {
            return self.stopped();
        }
        let watched = self.watched.clone();
        if self.tell_topics(watched).await.is_err() {
            return self.stopped();
        }
        if let Some(cmd) = first
            && self.ask(cmd).await.is_err()
        {
            return self.stopped();
        }
        loop {
            let sent = tokio::select! {
                read = read_line(&mut self.reader, &mut self.line) => match read {
                    Ok(true) => self.heard_line().await,
                    Ok(false) => return self.stopped(),
                    Err(error) => {
                        log::warn!("reading extension {}: {error}", self.manifest.id);
                        return self.stopped();
                    }
                },
                cmd = commands.recv() => match cmd {
                    Some(cmd) => self.ask(cmd).await,
                    None => return Ended::Removed,
                },
                Some(answered) = self.answering.join_next() => match answered {
                    Ok(answer) => self.send(&answer).await,
                    Err(error) => {
                        log::warn!("a call of extension {} ended: {error}", self.manifest.id);
                        Ok(())
                    }
                },
                changed = self.shown.changed() => match changed {
                    Ok(()) => {
                        let shown_now = self.shown.borrow_and_update().clone();
                        self.tell_shown(&shown_now).await
                    }
                    Err(_) => return Ended::Removed,
                },
                () = triggers.fired() => {
                    self.triggered = true;
                    Ok(())
                }
                Some(asked) = self.hook_asks.recv() => self.ask_hook(asked).await,
                changed = changed_topics(self.followed.as_mut()) => self.tell_topics(changed).await,
            };
            if let Err(error) = sent {
                log::info!("extension {} hung up: {error}", self.manifest.id);
                return self.stopped();
            }
        }
    }

    fn stopped(&self) -> Ended {
        Ended::Stopped {
            triggered: self.triggered,
        }
    }

    async fn heard_line(&mut self) -> io::Result<()> {
        let line = mem::take(&mut self.line);
        let heard = self.heard(&line).await;
        self.line = line;
        self.line.clear();
        self.line.shrink_to(KEPT_LINE_BYTES);
        heard
    }

    fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    async fn ask_hook(&mut self, asked: Asked) -> io::Result<()> {
        self.hooked.retain(|_, answer| !answer.is_closed());
        if asked.answer.is_closed() {
            return Ok(());
        }
        let id = self.take_id();
        self.hooked.insert(id, asked.answer);
        self.send(&ToExtension::Hook {
            id,
            hook: asked.hook.to_string(),
            event: asked.event,
        })
        .await
    }

    fn hook_answer(&self, body: &Value) -> Answer {
        Answer::from_word(body).unwrap_or_else(|| {
            log::debug!(
                "extension {} answered a hook with {body}, which counts as pass",
                self.manifest.id
            );
            Answer::Pass
        })
    }

    async fn tell_topics(&mut self, topics: BTreeSet<String>) -> io::Result<()> {
        for topic in topics {
            let value = self.ctx.hub.published(&topic).unwrap_or(Value::Null);
            self.send(&ToExtension::Topic { topic, value }).await?;
        }
        Ok(())
    }

    async fn ask(&mut self, cmd: Cmd) -> io::Result<()> {
        let id = self.take_id();
        let op = own_verb(&cmd.verb, self.manifest).to_string();
        self.asked.insert(id, cmd.reply);
        self.send(&ToExtension::Call {
            id,
            op,
            args: cmd.args,
        })
        .await
    }

    async fn heard(&mut self, line: &[u8]) -> io::Result<()> {
        let Some(message) = FromExtension::decode(line) else {
            log::debug!(
                "extension {} wrote a line that means nothing",
                self.manifest.id
            );
            return Ok(());
        };
        match message {
            FromExtension::Note { .. } => Ok(()),
            FromExtension::Done { id, body } => {
                if let Some(answer) = self.hooked.remove(&id) {
                    answer.send(self.hook_answer(&body)).ok();
                } else if let Some(reply) = self.asked.remove(&id) {
                    reply.ok(body);
                }
                Ok(())
            }
            FromExtension::Failed { id, code, msg } => {
                if let Some(answer) = self.hooked.remove(&id) {
                    answer.send(Answer::Pass).ok();
                } else if let Some(reply) = self.asked.remove(&id) {
                    reply.err(CmdError::new(known_code(&code), msg));
                }
                Ok(())
            }
            FromExtension::Call { id, op, args } => self.call_core(id, op, args).await,
            FromExtension::Publish { topic, value } => {
                self.publish(&topic, value);
                Ok(())
            }
        }
    }

    async fn call_core(&mut self, id: u64, op: String, args: Value) -> io::Result<()> {
        let refused = if !self.manifest.uses.contains(&op) {
            Some(("denied", format!("{} may not use {op}", self.manifest.name)))
        } else if !args.is_object() {
            Some(("bad_request", format!("{op}'s args must be an object")))
        } else {
            None
        };
        if let Some((code, msg)) = refused {
            return self
                .send(&ToExtension::Failed {
                    id,
                    code: code.into(),
                    msg,
                })
                .await;
        }
        let answer = self.ctx.hub.ask_from(self.client, &op, args);
        self.answering.spawn(async move {
            match answer.await {
                Ok(Ok(body)) => ToExtension::Done { id, body },
                Ok(Err(error)) => ToExtension::Failed {
                    id,
                    code: error.code.into(),
                    msg: error.msg,
                },
                Err(_) => ToExtension::Failed {
                    id,
                    code: "unavailable".into(),
                    msg: format!("{op} gave no answer"),
                },
            }
        });
        Ok(())
    }

    fn publish(&self, name: &str, value: Value) {
        let topic = self.manifest.topic(name);
        match (self.manifest.topics.get(name), value) {
            (Some(Kind::State), value @ Value::Object(_)) => self.ctx.state(&topic, value),
            (Some(Kind::List), Value::Array(rows)) => self.ctx.list(&topic, rows),
            (Some(_), _) => log::warn!(
                "extension {} published {topic} in the wrong shape",
                self.manifest.id
            ),
            (None, _) => log::warn!(
                "extension {} published {topic}, which its manifest doesn't name",
                self.manifest.id
            ),
        }
    }

    async fn tell_shown(&mut self, shown: &Arc<BTreeSet<String>>) -> io::Result<()> {
        let own = self.manifest.surface();
        let surfaces: Vec<&str> = shown
            .iter()
            .map(String::as_str)
            .filter(|surface| is_own_surface(surface, &own))
            .collect();
        self.send(&ToExtension::Tell {
            body: json!({ "shown": surfaces }),
        })
        .await
    }

    async fn send(&mut self, message: &ToExtension) -> io::Result<()> {
        time::timeout(SEND_TIMEOUT, self.writer.write_all(&message.encode()))
            .await
            .unwrap_or_else(|_| {
                Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "it stopped reading",
                ))
            })
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.hooks.unhook(&self.manifest.id);
        self.ctx.hub.drop_client(self.client);
    }
}

fn watch_followed(
    ctx: &Ctx,
    client: ClientId,
    manifest: &Manifest,
) -> (Option<Follower>, BTreeSet<String>) {
    if manifest.follows.is_empty() {
        return (None, BTreeSet::new());
    }
    let follows: Vec<String> = manifest.follows.iter().cloned().collect();
    let (follower, unwatched) = ctx.hub.watch(client, &follows);
    if !unwatched.is_empty() {
        log::warn!(
            "extension {} follows topics core doesn't have: {}",
            manifest.id,
            unwatched.join(", ")
        );
    }
    let watched = manifest
        .follows
        .iter()
        .filter(|topic| !unwatched.contains(topic))
        .cloned()
        .collect();
    (Some(follower), watched)
}

async fn changed_topics(followed: Option<&mut Follower>) -> BTreeSet<String> {
    match followed {
        Some(follower) => follower.changed_topics().await,
        None => std::future::pending().await,
    }
}

fn own_verb<'verb>(verb: &'verb str, manifest: &Manifest) -> &'verb str {
    verb.strip_prefix(&manifest.surface())
        .and_then(|rest| rest.strip_prefix('.'))
        .unwrap_or(verb)
}

fn is_own_surface(surface: &str, own: &str) -> bool {
    surface
        .strip_prefix(own)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

fn known_code(code: &str) -> &'static str {
    KNOWN_CODES
        .iter()
        .find(|known| **known == code)
        .copied()
        .unwrap_or("failed")
}
