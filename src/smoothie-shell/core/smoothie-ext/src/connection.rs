use std::collections::HashMap;
use std::env;
use std::io;
use std::os::fd::{FromRawFd, OwnedFd, RawFd};
use std::process;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, oneshot};

use crate::util::lines::read_line;
use crate::wire::{Answer, Failure, FromExtension, ToExtension};

const PASSED_SOCKET: RawFd = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Call { id: u64, op: String, args: Value },
    Hook { id: u64, hook: String, event: Value },
    Shown(Vec<String>),
    Topic { topic: String, value: Value },
}

type Answers = HashMap<u64, oneshot::Sender<Result<Value, Failure>>>;
type Waiting = Arc<Mutex<Option<Answers>>>;

static SOCKET_TAKEN: AtomicBool = AtomicBool::new(false);

pub struct Listener(UnixListener);

impl Listener {
    pub fn from_systemd() -> io::Result<Listener> {
        let me = process::id().to_string();
        let passed = env::var("LISTEN_PID").is_ok_and(|pid| pid == me)
            && env::var("LISTEN_FDS").is_ok_and(|count| count == "1");
        if !passed {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "no socket from systemd: run it as smoothie-ext@ID.service",
            ));
        }
        if SOCKET_TAKEN.swap(true, Ordering::SeqCst) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "the socket from systemd is taken already",
            ));
        }
        // SAFETY: systemd passed this process exactly this fd; SOCKET_TAKEN lets one call own it.
        let fd = unsafe { OwnedFd::from_raw_fd(PASSED_SOCKET) };
        rustix::io::fcntl_setfd(&fd, rustix::io::FdFlags::CLOEXEC)?;
        let listener = std::os::unix::net::UnixListener::from(fd);
        listener.set_nonblocking(true)?;
        Ok(Listener(UnixListener::from_std(listener)?))
    }

    pub async fn accept(&self) -> io::Result<(Core, Events)> {
        let (stream, _) = self.0.accept().await?;
        Ok(connect(stream))
    }
}

#[must_use]
pub fn connect(stream: UnixStream) -> (Core, Events) {
    let (reader, writer) = stream.into_split();
    let (events_in, events) = mpsc::unbounded_channel();
    let (out, out_queue) = mpsc::unbounded_channel();
    let waiting: Waiting = Arc::new(Mutex::new(Some(Answers::new())));
    tokio::spawn(read(reader, events_in, Arc::clone(&waiting)));
    tokio::spawn(write(writer, out_queue));
    let core = Core {
        out,
        waiting,
        next_id: Arc::new(AtomicU64::new(1)),
    };
    (core, Events(events))
}

pub struct Events(mpsc::UnboundedReceiver<Event>);

impl Events {
    pub async fn next(&mut self) -> Option<Event> {
        self.0.recv().await
    }
}

#[derive(Clone)]
pub struct Core {
    out: mpsc::UnboundedSender<FromExtension>,
    waiting: Waiting,
    next_id: Arc<AtomicU64>,
}

impl Core {
    pub fn reply(&self, id: u64, result: Result<Value, Failure>) {
        self.send(match result {
            Ok(body) => FromExtension::Done { id, body },
            Err(failure) => FromExtension::Failed {
                id,
                code: failure.code,
                msg: failure.msg,
            },
        });
    }

    pub fn answer(&self, id: u64, answer: Answer) {
        self.send(FromExtension::Done {
            id,
            body: Value::from(answer.word()),
        });
    }

    pub fn publish(&self, topic: &str, value: Value) {
        self.send(FromExtension::Publish {
            topic: topic.to_string(),
            value,
        });
    }

    pub fn call(
        &self,
        op: &str,
        args: Value,
    ) -> impl Future<Output = Result<Value, Failure>> + Send + 'static {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (answered, answer) = oneshot::channel();
        if let Some(waiting) = lock(&self.waiting).as_mut() {
            waiting.insert(id, answered);
            self.send(FromExtension::Call {
                id,
                op: op.to_string(),
                args,
            });
        }
        async move {
            answer
                .await
                .unwrap_or_else(|_| Err(Failure::new("unavailable", "core hung up")))
        }
    }

    fn send(&self, message: FromExtension) {
        self.out.send(message).ok();
    }
}

fn lock(waiting: &Waiting) -> MutexGuard<'_, Option<Answers>> {
    waiting.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn read(reader: OwnedReadHalf, events: mpsc::UnboundedSender<Event>, waiting: Waiting) {
    let mut reader = BufReader::new(reader);
    let mut line = Vec::new();
    loop {
        line.clear();
        if !matches!(read_line(&mut reader, &mut line).await, Ok(true)) {
            break;
        }
        let Some(message) = ToExtension::decode(&line) else {
            continue;
        };
        let event = match message {
            ToExtension::Done { id, body } => {
                answered(&waiting, id, Ok(body));
                continue;
            }
            ToExtension::Failed { id, code, msg } => {
                answered(&waiting, id, Err(Failure { code, msg }));
                continue;
            }
            ToExtension::Call { id, op, args } => Event::Call { id, op, args },
            ToExtension::Hook { id, hook, event } => Event::Hook { id, hook, event },
            ToExtension::Tell { body } => Event::Shown(shown(&body)),
            ToExtension::Topic { topic, value } => Event::Topic { topic, value },
        };
        events.send(event).ok();
    }
    lock(&waiting).take();
}

fn answered(waiting: &Waiting, id: u64, result: Result<Value, Failure>) {
    let answered = lock(waiting)
        .as_mut()
        .and_then(|waiting| waiting.remove(&id));
    if let Some(answered) = answered {
        answered.send(result).ok();
    }
}

fn shown(body: &Value) -> Vec<String> {
    body.get("shown")
        .and_then(Value::as_array)
        .map(|surfaces| {
            surfaces
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

async fn write(mut writer: OwnedWriteHalf, mut out: mpsc::UnboundedReceiver<FromExtension>) {
    while let Some(message) = out.recv().await {
        if writer.write_all(&message.encode()).await.is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    use super::*;

    fn core_side(stream: UnixStream) -> (BufReader<OwnedReadHalf>, OwnedWriteHalf) {
        let (reader, writer) = stream.into_split();
        (BufReader::new(reader), writer)
    }

    async fn heard(core: &mut BufReader<OwnedReadHalf>) -> FromExtension {
        let mut line = String::new();
        core.read_line(&mut line)
            .await
            .expect("a line from the extension");
        FromExtension::decode(line.as_bytes()).expect("a message")
    }

    #[tokio::test]
    async fn calls_hooks_shown_and_topics_arrive_as_events() {
        let (ours, theirs) = UnixStream::pair().expect("a socket pair");
        let (_ours, mut events) = connect(ours);
        let (_, mut core) = core_side(theirs);
        for message in [
            ToExtension::Call {
                id: 1,
                op: "jump".into(),
                args: json!({}),
            },
            ToExtension::Hook {
                id: 2,
                hook: "notify.incoming".into(),
                event: json!({"app": "code"}),
            },
            ToExtension::Tell {
                body: json!({"shown": ["ext.probe"]}),
            },
            ToExtension::Topic {
                topic: "focus".into(),
                value: json!({}),
            },
        ] {
            core.write_all(&message.encode()).await.expect("written");
        }
        assert!(matches!(
            events.next().await,
            Some(Event::Call { id: 1, .. })
        ));
        assert!(matches!(
            events.next().await,
            Some(Event::Hook { id: 2, .. })
        ));
        assert_eq!(
            events.next().await,
            Some(Event::Shown(vec!["ext.probe".into()]))
        );
        assert!(matches!(events.next().await, Some(Event::Topic { .. })));
    }

    #[tokio::test]
    async fn a_call_to_core_gets_the_answer_with_its_id() {
        let (ours, theirs) = UnixStream::pair().expect("a socket pair");
        let (ours, _events) = connect(ours);
        let (mut heard_from, mut core) = core_side(theirs);
        let first = ours.call("windows.focus", json!({"a": 1}));
        let second = ours.call("windows.focus", json!({"a": 2}));
        let FromExtension::Call { id: first_id, .. } = heard(&mut heard_from).await else {
            panic!("not a call");
        };
        let FromExtension::Call { id: second_id, .. } = heard(&mut heard_from).await else {
            panic!("not a call");
        };
        for reply in [
            ToExtension::Failed {
                id: second_id,
                code: "denied".into(),
                msg: "no".into(),
            },
            ToExtension::Done {
                id: first_id,
                body: json!({"ok": true}),
            },
        ] {
            core.write_all(&reply.encode()).await.expect("written");
        }
        assert_eq!(first.await, Ok(json!({"ok": true})));
        assert_eq!(second.await, Err(Failure::new("denied", "no")));
    }

    #[tokio::test]
    async fn a_call_waiting_when_core_hangs_up_or_made_after_is_unavailable() {
        let (ours, theirs) = UnixStream::pair().expect("a socket pair");
        let (ours, mut events) = connect(ours);
        let waiting = ours.call("windows.focus", json!({}));
        drop(theirs);
        assert_eq!(events.next().await, None);
        let after = ours.call("windows.focus", json!({}));
        for call in [waiting, after] {
            assert_eq!(
                call.await.map_err(|failure| failure.code),
                Err("unavailable".into())
            );
        }
    }

    #[tokio::test]
    async fn a_call_is_answered_with_no_one_reading_events() {
        let (ours, theirs) = UnixStream::pair().expect("a socket pair");
        let (ours, events) = connect(ours);
        drop(events);
        let (mut heard_from, mut core) = core_side(theirs);
        let shown = ToExtension::Tell {
            body: json!({"shown": []}),
        };
        core.write_all(&shown.encode()).await.expect("written");
        let call = ours.call("windows.focus", json!({}));
        let FromExtension::Call { id, .. } = heard(&mut heard_from).await else {
            panic!("not a call");
        };
        let done = ToExtension::Done {
            id,
            body: json!({}),
        };
        core.write_all(&done.encode()).await.expect("written");
        assert_eq!(call.await, Ok(json!({})));
    }

    #[tokio::test]
    async fn replies_and_hook_answers_go_back_with_their_ids() {
        let (ours, theirs) = UnixStream::pair().expect("a socket pair");
        let (ours, _events) = connect(ours);
        let (mut heard_from, _core) = core_side(theirs);
        let handed = ours.clone();
        ours.reply(7, Err(Failure::new("not_found", "gone")));
        handed.answer(8, Answer::Cancel);
        ours.publish("sessions", json!([]));
        assert_eq!(
            heard(&mut heard_from).await,
            FromExtension::Failed {
                id: 7,
                code: "not_found".into(),
                msg: "gone".into()
            }
        );
        assert_eq!(
            heard(&mut heard_from).await,
            FromExtension::Done {
                id: 8,
                body: json!("cancel")
            }
        );
        assert!(matches!(
            heard(&mut heard_from).await,
            FromExtension::Publish { .. }
        ));
    }
}
