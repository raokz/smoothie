mod actions;
mod answer;
mod call;
mod end;
mod errand;
mod events;
mod hands_free;
mod held;
mod lines;
mod over;
mod server;
mod transport;
mod uplink;
mod words;

use std::collections::BTreeSet;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use serde_json::Value;
use smoothie_link_core::NodeHandle;
use smoothie_link_core::lock;
use smoothie_link_proto::PublicKey;
use tokio::sync::mpsc;
use tokio::sync::oneshot;
use tokio::sync::watch;
use zbus::Connection;

use self::call::ANSWER;
use self::call::DeviceCall;
use self::call::Phase;
use self::end::Closing;
use self::errand::Underway;
use self::events::Event;
use self::events::Events;
use self::events::Reply;
use self::events::Told;
use self::events::Wish;
use self::hands_free::Here;
use self::held::Doing;
use self::held::Held;
use self::held::Mine;
use self::held::View;
use self::server::BUS_NAME;
use self::server::OBJECT_PATH;
use self::server::Phone;
use crate::bluetooth::BluetoothRoute;
use crate::desktop_notice::Note;
use crate::desktop_notice::Notifier;
use crate::devices::Devices;
use crate::devices::device_name;
use crate::presses::Press;
use crate::presses::Presses;

const OPEN_HERE: &str = "open_here";
const UNSUPPORTED: &str = "unsupported";
const PHONE_CALLS: &str = "phone_calls";

#[derive(Clone)]
pub(crate) struct Calls {
    events: Events,
}

impl Calls {
    pub(crate) fn start(
        bus: Connection,
        node: NodeHandle,
        devices: &Devices,
        notifier: Notifier,
        bluetooth: Option<BluetoothRoute>,
    ) -> Self {
        let (events, received) = mpsc::unbounded_channel();
        let forgetting = events.clone();
        devices.on_forget(move |device| {
            forgetting.send(Event::Forgotten(device.to_owned())).ok();
        });
        let view = Arc::new(Mutex::new(View::default()));
        let phone = Phone::new(Arc::clone(&view), events.clone());
        let own_events = events.clone();
        let ready = bluetooth.as_ref().map(BluetoothRoute::hands_free_readiness);
        tokio::spawn(async move {
            if let Err(error) = claim(&bus, phone).await {
                log::warn!("calls can't reach the desktop: {error}");
                return;
            }
            let actor = Actor {
                bus,
                node,
                notifier,
                view,
                held: Held::default(),
                presses: Presses::default(),
                bluetooth,
                events: own_events,
                here: None,
                underway: None,
                closing: None,
                releasing: None,
                generation: 0,
                ready,
            };
            actor.run(received).await;
        });
        Self { events }
    }

    pub(crate) fn handles(kind: &str) -> bool {
        Told::of(kind).is_some()
    }

    pub(crate) fn on_packet(&self, peer: PublicKey, kind: &str, body: Value) {
        let Some(told) = Told::of(kind) else {
            return;
        };
        if self.events.send(Event::Told { peer, told, body }).is_err() {
            log::debug!("{peer} sent {kind} after calls stopped");
        }
    }

    pub(crate) fn devices_changed(&self) {
        self.events.send(Event::DevicesChanged).ok();
    }

    pub(crate) async fn shut_down(&self) {
        let (done, stopped) = oneshot::channel();
        if self.events.send(Event::Stop(done)).is_ok() {
            stopped.await.ok();
        }
    }
}

async fn claim(bus: &Connection, phone: Phone) -> zbus::Result<()> {
    bus.object_server().at(OBJECT_PATH, phone).await?;
    bus.request_name(BUS_NAME).await
}

struct Actor {
    bus: Connection,
    node: NodeHandle,
    notifier: Notifier,
    view: Arc<Mutex<View>>,
    held: Held,
    presses: Presses,
    bluetooth: Option<BluetoothRoute>,
    events: Events,
    here: Option<Here>,
    underway: Option<Underway>,
    closing: Option<Closing>,
    releasing: Option<tokio::task::JoinHandle<()>>,
    generation: u64,
    ready: Option<watch::Receiver<BTreeSet<String>>>,
}

async fn readiness_changed(ready: &mut Option<watch::Receiver<BTreeSet<String>>>) {
    if let Some(ready) = ready
        && ready.changed().await.is_ok()
    {
        return;
    }
    std::future::pending::<()>().await;
}

impl Actor {
    async fn run(mut self, mut events: mpsc::UnboundedReceiver<Event>) {
        loop {
            let closed = self.closing.as_ref().map(|closing| closing.until);
            tokio::select! {
                Some(event) = events.recv() => {
                    let before = self.view();
                    if self.on_event(event).await {
                        return;
                    }
                    self.forget_closed();
                    self.check_errand();
                    let after = self.view();
                    if after != before {
                        self.publish(after).await;
                    }
                }
                () = readiness_changed(&mut self.ready) => {
                    let after = self.view();
                    self.publish(after).await;
                }
                () = end::closing_due(closed) => {
                    self.closing = None;
                    let after = self.view();
                    self.publish(after).await;
                }
                press = self.presses.next_overdue() => {
                    let before = self.view();
                    self.press_overdue(&press).await;
                    let after = self.view();
                    if after != before {
                        self.publish(after).await;
                    }
                }
                else => return,
            }
        }
    }

    fn view(&self) -> View {
        let ready = |device: &str| self.hands_free_ready(device);
        let mine = Mine {
            ready: &ready,
            doing: self.underway.as_ref().map(|underway| Doing {
                errand: underway.errand,
                device: &underway.device,
                key: &underway.call.key,
            }),
            closing: self
                .closing
                .as_ref()
                .map(|closing| (closing.device.as_str(), closing.key.as_str())),
        };
        self.held.view(&mine, self.here.as_ref())
    }

    fn hands_free_ready(&self, device: &str) -> bool {
        self.bluetooth
            .as_ref()
            .is_some_and(|bluetooth| bluetooth.hands_free_ready(device))
    }

    async fn on_event(&mut self, event: Event) -> bool {
        match event {
            Event::Told { peer, told, body } => match told {
                Told::Call => self.heard(peer, &body).await,
                Told::Ended => self.ended(peer, &body),
                Told::Active => self.active(peer, &body),
                Told::Pressed => self.pressed(peer, &body).await,
            },
            Event::Wish(wish) => self.wished(wish).await,
            Event::Taken { id, result } => self.taken(id, result).await,
            Event::EndDone { id, result } => self.end_done(id, result).await,
            Event::ErrandLost(id) => self.errand_lost(id).await,
            Event::Muted {
                generation,
                on,
                result,
            } => self.muted(generation, on, result).await,
            Event::HereEnded(generation, end) => self.here_ended(generation, end).await,
            Event::ErrandChecked { id, over } => self.errand_checked(id, over).await,
            Event::DevicesChanged => self.keep_linked().await,
            Event::Forgotten(device) => {
                self.held.drop_device(&device);
                if self.here.as_ref().is_some_and(|here| here.device == device) {
                    self.release();
                }
            }
            Event::Stop(done) => {
                self.stop().await;
                done.send(()).ok();
                return true;
            }
        }
        false
    }

    async fn heard(&mut self, peer: PublicKey, body: &Value) {
        let Some(call) = DeviceCall::read(body, now_s()) else {
            log::debug!("{peer} sent a call that doesn't read");
            return;
        };
        let name = device_name(&self.node, peer).await;
        let device = peer.to_string();
        let key = call.key.clone();
        let active = call.phase == Phase::Active;
        let lost_key = self
            .here
            .as_ref()
            .is_some_and(|here| here.device == device && !self.held.has_key(&device, &here.key));
        self.held.heard(&device, &name, call);
        if lost_key
            && active
            && let Some(here) = self.here.as_mut()
        {
            here.key.clone_from(&key);
        }
        if let Some(here) = self.here.as_mut()
            && here.device == device
            && here.key == key
            && let Some(told) = self.held.call(&device, &key)
        {
            here.call.take_caller(told);
        }
    }

    fn ended(&mut self, peer: PublicKey, body: &Value) {
        let Some(key) = body.get("key").and_then(Value::as_str) else {
            return;
        };
        let device = peer.to_string();
        self.held.ended(&device, key);
        if let Some(here) = self.here.as_mut()
            && here.device == device
            && here.key == key
            && let Some(next) = self.held.active_key(&device)
        {
            here.key = next;
        }
    }

    fn active(&mut self, peer: PublicKey, body: &Value) {
        let Some(keys) = body.get("keys").and_then(Value::as_array) else {
            return;
        };
        let keys: HashSet<String> = keys
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        self.held.keep_only(&peer.to_string(), &keys);
    }

    async fn keep_linked(&mut self) {
        let Ok(views) = self.node.devices().await else {
            return;
        };
        let linked: HashSet<String> = views
            .into_iter()
            .filter(smoothie_link_core::DeviceView::is_linked)
            .map(|view| view.key)
            .collect();
        self.held.keep_linked(&linked);
    }

    async fn pressed(&mut self, peer: PublicKey, body: &Value) {
        let (Some(key), Some(what)) = (
            body.get("key").and_then(Value::as_str),
            body.get("what").and_then(Value::as_str),
        ) else {
            return;
        };
        let device = peer.to_string();
        if !self.presses.answered(&device, key, what) {
            log::debug!("{peer} answered a call press nobody is waiting on");
            return;
        }
        let needs = body.get("needs").and_then(Value::as_str);
        let done = body.get("done").and_then(Value::as_bool);
        log::info!(
            "{peer} pressed {what} on its call notification: done {done:?}, needs {needs:?}"
        );
        if what == ANSWER {
            if needs == Some(PHONE_CALLS) {
                let title = words::phone_calls(&self.name_of(peer).await);
                self.notice(&title, "").await;
            }
            return;
        }
        if done != Some(true) && self.ends_instead(peer, key, what).await {
            return;
        }
        let (note, title) = match (needs, done) {
            (Some(OPEN_HERE), _) => (
                words::OPEN_HERE_NOTE,
                words::open_here(&self.name_of(peer).await),
            ),
            (Some(PHONE_CALLS), _) => (
                words::PHONE_CALLS_NOTE,
                words::phone_calls(&self.name_of(peer).await),
            ),
            (Some(UNSUPPORTED), _) => (
                words::UNSUPPORTED_NOTE,
                words::unsupported(&self.name_of(peer).await),
            ),
            (_, Some(false)) => (
                words::NOT_PRESSED_NOTE,
                words::not_pressed(&self.name_of(peer).await),
            ),
            _ => return,
        };
        self.held.noted(&device, key, note);
        self.notice(&title, "").await;
    }

    async fn ends_instead(&mut self, peer: PublicKey, key: &str, what: &str) -> bool {
        let device = peer.to_string();
        let Some(call) = self
            .held
            .call(&device, key)
            .filter(|call| call.hang_up_press() == what)
            .cloned()
        else {
            return false;
        };
        let name = self.name_of(peer).await;
        self.ends_over_bluetooth(&device, &call, &name)
    }

    async fn name_of(&self, peer: PublicKey) -> String {
        device_name(&self.node, peer).await
    }

    async fn press_overdue(&mut self, press: &Press) {
        if press.action == ANSWER {
            log::debug!("{} never said whether it answered the call", press.device);
            return;
        }
        let Ok(peer) = press.device.parse::<PublicKey>() else {
            return;
        };
        self.held
            .noted(&press.device, &press.key, words::NO_ANSWER_NOTE);
        let name = self.name_of(peer).await;
        let body = words::maybe_not_pressed(&press.action);
        self.notice(&words::no_answer(&name), &body).await;
    }

    async fn notice(&self, summary: &str, body: &str) {
        self.notifier.show(Note::plain(summary, body)).await;
    }

    async fn publish(&self, view: View) {
        *lock(&self.view) = view;
        let Ok(iface) = self
            .bus
            .object_server()
            .interface::<_, Phone>(OBJECT_PATH)
            .await
        else {
            return;
        };
        let phone = iface.get().await;
        let emitter = iface.signal_emitter();
        if let Err(error) = phone.call_changed(emitter).await {
            log::debug!("a call change was not signalled: {error}");
        }
        phone.account_changed(emitter).await.ok();
    }
}

pub(super) fn now_s() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .unwrap_or_default()
}
