use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::BufReader;
use tokio::net::UnixStream;
use tokio::time::Instant;

use super::changed::{Changed, take_arrived_events};
use super::drag::{self, Drag, DragEvent};
use super::pinch::{self, Pinch, PinchEvent};
use super::rise;
use super::shortcuts::Shortcuts;
use super::slots::Slots;
use super::socket::query;
use super::swipe::{self, SwipeEvent};
use super::{commands, plugins, rows};
use crate::hub::Follower;
use crate::mailbox::Cmd;
use crate::module::Ctx;
use crate::modules::bar::{self, Numbering};
use crate::modules::input;
use crate::modules::launch::WindowEvent;
use crate::modules::windows;
use crate::util::lines::read_line;
use crate::util::sleep_until;

const EVENT_BUFFER_BYTES: usize = 16 * 1024;
const READ_AGAIN_AFTER: Duration = Duration::from_secs(1);
const CLIENTS_SETTLE: Duration = Duration::from_millis(250);
pub(super) const TOUCHPAD_TOPIC: &str = "hypr.touchpad";
pub(super) const CLIENTS_TOPIC: &str = "hypr.clients";

pub(super) struct Layout {
    workspaces: Value,
    monitors: Value,
    bars: BTreeSet<String>,
    drag: Drag,
    pinch: Pinch,
    slots: Slots,
    touches: u64,
    shortcuts: Shortcuts,
    workspaces_unread: bool,
    active_unread: bool,
    plugins_unread: bool,
    clients: ClientsRead,
}

#[derive(Default)]
struct ClientsRead {
    followed: bool,
    read_at: Option<Instant>,
}

impl Layout {
    pub(super) fn new(shortcuts: Shortcuts) -> Layout {
        Layout {
            workspaces: Value::Null,
            monitors: Value::Null,
            bars: BTreeSet::new(),
            drag: Drag::default(),
            pinch: Pinch::default(),
            slots: Slots::default(),
            touches: 0,
            shortcuts,
            workspaces_unread: false,
            active_unread: false,
            plugins_unread: false,
            clients: ClientsRead::default(),
        }
    }

    pub(super) fn command(&mut self, ctx: &Ctx, cmd: Cmd) {
        let topic = cmd
            .args
            .get("topic")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        match cmd.verb.as_str() {
            "topic.open" => {
                self.bars.insert(topic.clone());
                self.publish_bar(ctx, &topic);
            }
            "topic.close" => {
                self.bars.remove(&topic);
            }
            _ => commands::answer(ctx, cmd, &self.shortcuts),
        }
    }

    fn publish_bar(&self, ctx: &Ctx, topic: &str) {
        let not_read_yet = self.monitors.is_null();
        if not_read_yet {
            return;
        }
        let Some((_, args)) = smoothie_core_proto::topic::split(topic) else {
            return;
        };
        let numbering = Numbering::of_bar(ctx.hub.get(bar::TOPIC).as_ref());
        let rows =
            rows::bar(&args[0], &self.workspaces, &self.monitors, numbering).unwrap_or_default();
        ctx.list(topic, rows);
    }

    fn publish_bars(&self, ctx: &Ctx) {
        for topic in &self.bars {
            self.publish_bar(ctx, topic);
        }
    }

    pub(super) async fn follow(
        &mut self,
        ctx: &Ctx,
        stream: UnixStream,
        bar_changes: &mut Follower,
    ) {
        let mut clients_followed = ctx
            .hub
            .subscribed(CLIENTS_TOPIC)
            .expect("the module declares its topic before it runs");
        self.clients.followed = *clients_followed.borrow_and_update();
        self.refresh(ctx, Changed::EVERYTHING).await;
        let mut events = BufReader::with_capacity(EVENT_BUFFER_BYTES, stream);
        let mut line = Vec::new();
        loop {
            tokio::select! {
                got = read_line(&mut events, &mut line) => {
                    if !matches!(got, Ok(true)) {
                        return;
                    }
                    let changed = take_arrived_events(&mut events, &mut line).await;
                    self.refresh(ctx, changed).await;
                }
                _ = bar_changes.changed_topics() => self.publish_bars(ctx),
                Ok(()) = clients_followed.changed() => {
                    self.clients.followed = *clients_followed.borrow_and_update();
                    self.clients.read_at = self.clients.followed.then(Instant::now);
                }
                () = sleep_until(self.clients.read_at) => {
                    self.clients.read_at = None;
                    self.read_clients(ctx).await;
                }
                () = tokio::time::sleep(READ_AGAIN_AFTER), if self.workspaces_unread || self.active_unread || self.plugins_unread => {
                    let again = Changed::reading(self.workspaces_unread, self.active_unread, self.plugins_unread);
                    self.refresh(ctx, again).await;
                }
                cmd = ctx.cmd() => self.command(ctx, cmd),
            }
        }
    }

    fn hear_pinches(&mut self, ctx: &Ctx, events: Vec<PinchEvent>) {
        let mut moved = false;
        for event in events {
            moved |= self.pinch.follow(event);
        }
        if moved {
            ctx.state(pinch::TOPIC, self.pinch.json());
        }
    }

    async fn refresh(&mut self, ctx: &Ctx, changed: Changed) {
        if changed.touches > 0 {
            self.touches += changed.touches;
            ctx.state(TOUCHPAD_TOPIC, json!({"touches": self.touches}));
        }
        for event in &changed.rise_events {
            ctx.val(rise::TOPIC, event.json());
        }
        for event in &changed.window_events {
            event.tell(&ctx.hub);
        }
        if changed.config_loads + changed.status_changes > 0 {
            match plugins::read().await {
                Ok(loaded) => {
                    self.plugins_unread = false;
                    ctx.state(plugins::TOPIC, loaded);
                }
                Err(error) => {
                    log::warn!("Hyprland: {error}");
                    self.plugins_unread = true;
                    none_known_yet(ctx);
                }
            }
        }
        if changed.config_loads > 0 {
            ctx.hub
                .tell(windows::MODULE, windows::HYPRLAND_RELOADED, json!({}));
            ctx.hub
                .tell(input::MODULE, input::HYPRLAND_RELOADED, json!({}));
        }
        let drag_before = self.drag;
        for event in [changed.drag_started, changed.drag_moved]
            .into_iter()
            .flatten()
        {
            self.drag.follow(event);
        }
        if changed.drag_ended {
            self.drag.follow(DragEvent::Ended);
        }
        if self.drag != drag_before || changed.drag_ended {
            ctx.state(drag::TOPIC, self.drag.json());
        }
        self.hear_pinches(ctx, changed.pinch_events);
        let (swipe_moves, swipe_over_and_after) = swipe::split_at_over(&changed.swipe_events);
        publish_swipes(ctx, swipe_moves);
        if changed.layout {
            self.read_workspaces(ctx, &changed.window_events).await;
        }
        if changed.active_window {
            self.read_active_window(ctx).await;
        }
        publish_swipes(ctx, swipe_over_and_after);
        if self.clients.followed && (changed.layout || changed.active_window) {
            self.clients
                .read_at
                .get_or_insert(Instant::now() + CLIENTS_SETTLE);
        }
    }

    async fn read_workspaces(&mut self, ctx: &Ctx, window_events: &[WindowEvent]) {
        match tokio::join!(query("workspaces"), query("monitors")) {
            (Ok(workspaces), Ok(monitors)) => {
                self.slots.apply(window_events, &monitors);
                let workspaces = self.slots.without_slots(workspaces);
                ctx.list("hypr.workspaces", rows::workspaces(&workspaces));
                ctx.list("hypr.monitors", rows::monitors(&monitors));
                self.workspaces = workspaces;
                self.monitors = monitors;
                self.publish_bars(ctx);
                self.workspaces_unread = false;
            }
            (Err(error), _) | (_, Err(error)) => {
                log::warn!("Hyprland: {error}");
                self.workspaces_unread = true;
            }
        }
    }

    async fn read_active_window(&mut self, ctx: &Ctx) {
        match query("activewindow").await {
            Ok(window) => {
                let props = window_props(&window).await;
                ctx.state("hypr.active", rows::active(&window, props.as_ref()));
                self.active_unread = false;
            }
            Err(error) => {
                log::warn!("Hyprland: {error}");
                self.active_unread = true;
            }
        }
    }

    async fn read_clients(&mut self, ctx: &Ctx) {
        if !self.clients.followed {
            return;
        }
        match query("clients").await {
            Ok(clients) => ctx.list(CLIENTS_TOPIC, rows::clients(&clients)),
            Err(error) => {
                log::warn!("Hyprland: {error}");
                self.clients.read_at = Some(Instant::now() + READ_AGAIN_AFTER);
            }
        }
    }
}

fn none_known_yet(ctx: &Ctx) {
    if ctx.hub.published(plugins::TOPIC).is_none() {
        ctx.state(plugins::TOPIC, json!({}));
    }
}

fn publish_swipes(ctx: &Ctx, events: &[SwipeEvent]) {
    for event in events {
        ctx.val(swipe::TOPIC, event.json());
    }
}

async fn window_props(window: &Value) -> Option<Value> {
    let address = window.get("address").and_then(Value::as_str)?;
    query(&format!("getprop address:{address} opaque"))
        .await
        .inspect_err(|error| log::warn!("Hyprland: {error}"))
        .ok()
}
