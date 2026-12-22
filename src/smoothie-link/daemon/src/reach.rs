use std::future;
use std::future::Future;
use std::mem;
use std::sync::Arc;
use std::sync::Mutex as StdMutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use futures_lite::Stream;
use futures_lite::StreamExt;
use smoothie_link_core::LinkKind;
use smoothie_link_core::NodeHandle;
use smoothie_link_core::Via;
use smoothie_link_core::lock;
use tokio::sync::Mutex;
use tokio::sync::mpsc;
use tokio::time;
use tokio::time::Instant;

use crate::group_check::GroupCheck;
use crate::group_state::GroupState;
use crate::group_unit::GROUP_INTERFACE;
use crate::group_unit::GroupUnit;
use crate::marker::Marker;

const RECHECK: Duration = Duration::from_secs(30);
const WAKE_QUEUE: usize = 1;
const MARKER_SHOWN_FOR: Duration = Duration::from_mins(2);

#[derive(Clone)]
pub(crate) struct Reach {
    group: Option<GroupUnit>,
    group_state: GroupState,
    pairing: Arc<AtomicBool>,
    asked_again: Arc<AtomicBool>,
    marker_shown_until: Arc<StdMutex<Option<Instant>>>,
    setup_running: Arc<Mutex<bool>>,
    wake: mpsc::Sender<()>,
}

impl Reach {
    pub(crate) fn new(group: Option<GroupUnit>, user: &str) -> (Self, mpsc::Receiver<()>) {
        let (wake, woken) = mpsc::channel(WAKE_QUEUE);
        let reach = Self {
            group,
            group_state: GroupState::new(user),
            pairing: Arc::new(AtomicBool::new(false)),
            asked_again: Arc::new(AtomicBool::new(true)),
            marker_shown_until: Arc::new(StdMutex::new(None)),
            setup_running: Arc::new(Mutex::new(false)),
            wake,
        };
        (reach, woken)
    }

    pub(crate) fn group_state(&self) -> &GroupState {
        &self.group_state
    }

    pub(crate) fn devices_changed(&self) {
        self.check_again();
    }

    pub(crate) fn open_for_pairing(&self) {
        self.pairing.store(true, Ordering::Relaxed);
        self.ask_again();
    }

    pub(crate) fn show_marker(&self) {
        *lock(&self.marker_shown_until) = Some(Instant::now() + MARKER_SHOWN_FOR);
        self.check_again();
    }

    fn marker_shown_until(&self) -> Option<Instant> {
        let mut until = lock(&self.marker_shown_until);
        if until.is_some_and(|until| until <= Instant::now()) {
            *until = None;
        }
        *until
    }

    fn check_again(&self) {
        self.wake.try_send(()).ok();
    }

    fn ask_again(&self) {
        self.asked_again.store(true, Ordering::Relaxed);
        self.check_again();
    }

    pub(crate) async fn hand_over_to_setup<T>(
        &self,
        start: impl Future<Output = zbus::Result<T>>,
    ) -> zbus::Result<T> {
        let mut setup_running = self.setup_running.lock().await;
        *setup_running = true;
        let started = start.await;
        if started.is_err() {
            *setup_running = false;
            drop(setup_running);
            self.ask_again();
        }
        started
    }

    pub(crate) async fn take_back_from_setup(&self) {
        *self.setup_running.lock().await = false;
        self.ask_again();
    }

    pub(crate) async fn shut_down(&self) {
        if let Some(group) = &self.group
            && let Err(error) = group.set(false, None).await
        {
            log::warn!("the direct Wi-Fi group stays up: {error}");
        }
        self.group_state.stop_following();
    }

    pub(crate) async fn look_now(&self) {
        self.ask_again();
        if let Some(group) = &self.group
            && let Err(error) = group.try_again().await
        {
            log::warn!("the direct Wi-Fi group can't be asked to try again: {error}");
        }
    }

    pub(crate) fn pairing_ended(&self) {
        self.pairing.store(false, Ordering::Relaxed);
        self.check_again();
    }
}

pub(crate) async fn follow(
    reach: Reach,
    node: NodeHandle,
    marker: Option<Marker>,
    mut woken: mpsc::Receiver<()>,
) {
    let mut released = None;
    let mut units_followed = true;
    let mut group = GroupCheck::default();
    loop {
        if released.is_none() {
            released = ap0_released(&reach, &mut units_followed).await;
        }
        let Ok(devices) = node.devices().await else {
            return;
        };
        let pairing = reach.pairing.load(Ordering::Relaxed);
        let unreached = devices
            .iter()
            .any(|device| device.via() != Some(Via::Network));
        let through_group = devices
            .iter()
            .any(|device| device.link == Some(LinkKind::WifiDirect));
        let setup_running = reach.setup_running.lock().await;
        let group_wanted = !*setup_running && (pairing || unreached || through_group);
        if reach.asked_again.swap(false, Ordering::Relaxed) {
            group.forget_gave_up();
        }
        let group_running = match &reach.group {
            Some(unit) => group.run(unit, &reach.group_state, group_wanted).await,
            None => false,
        };
        let interface = group_running.then(|| GROUP_INTERFACE.to_owned());
        if node.set_direct_group_interface(interface).await.is_err() {
            return;
        }
        drop(setup_running);
        let shown_until = reach.marker_shown_until();
        if let Some(marker) = &marker
            && let Err(error) = marker
                .set(pairing || unreached || shown_until.is_some())
                .await
        {
            log::debug!("the Bluetooth marker: {error}");
        }
        tokio::select! {
            woke = woken.recv() => if woke.is_none() { return },
            freed = next_release(&mut released) => if freed.is_none() { released = None },
            () = group.hold_lifted() => group.forget_gave_up(),
            () = time::sleep_until(next_check(shown_until)) => {}
        }
    }
}

fn next_check(marker_shown_until: Option<Instant>) -> Instant {
    let recheck = Instant::now() + RECHECK;
    marker_shown_until.map_or(recheck, |until| until.min(recheck))
}

async fn ap0_released(
    reach: &Reach,
    followed: &mut bool,
) -> Option<impl Stream<Item = ()> + Unpin + use<>> {
    match reach.group.as_ref()?.ap0_released().await {
        Ok(released) => {
            if !mem::replace(followed, true) {
                log::info!("ap0's units are followed again");
            }
            Some(released)
        }
        Err(error) => {
            if mem::replace(followed, false) {
                log::warn!("can't follow ap0's units, so checks wait for the timer: {error}");
            }
            None
        }
    }
}

async fn next_release(released: &mut Option<impl Stream<Item = ()> + Unpin>) -> Option<()> {
    match released {
        Some(stops) => stops.next().await,
        None => future::pending().await,
    }
}
