use std::sync::Arc;
use std::time::Duration;

use tokio::task::JoinHandle;
use tokio::time;
use zbus::Connection;

use super::Actor;
use super::Event;
use super::Events;
use super::call::DeviceCall;
use super::call::Phase;
use super::end;
use super::hands_free;
use super::hands_free::DROP_LIMIT;
use super::hands_free::Failure;
use super::hands_free::Link;
use super::lines::Wanted;
use super::lines::any_call;
use super::lines::listed;
use crate::bluetooth::BluetoothRoute;

const PREVIOUS_LIMIT: Duration = Duration::from_secs(2 * DROP_LIMIT.as_secs() + 1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Errand {
    Answer,
    End,
}

pub(super) struct Underway {
    pub(super) id: u64,
    pub(super) errand: Errand,
    pub(super) device: String,
    pub(super) device_name: String,
    pub(super) call: DeviceCall,
    pub(super) address: String,
    pub(super) handle: JoinHandle<()>,
    pub(super) checking: bool,
    pub(super) link: Arc<Link>,
}

#[derive(Clone)]
pub(super) struct Whom {
    pub(super) device: String,
    pub(super) device_name: String,
    pub(super) call: DeviceCall,
}

impl Actor {
    pub(super) fn start(&mut self, errand: Errand, whom: Whom) -> bool {
        let route = self.bluetooth.clone();
        let address = route.as_ref().and_then(|route| route.address(&whom.device));
        let (Some(route), Some(address)) = (route, address) else {
            return false;
        };
        if let Some(replaced) = self.underway.take() {
            replaced.handle.abort();
            self.let_go(&replaced);
        }
        self.generation += 1;
        let id = self.generation;
        let link = Arc::new(Link::default());
        route.call_here(&whom.device, true);
        let task = Task {
            bus: self.bus.clone(),
            events: self.events.clone(),
            route,
            errand,
            address: address.clone(),
            number: whom.call.number.clone(),
            ringing: whom.call.phase == Phase::Ringing,
            alone: self.held.has_one_call(&whom.device),
            link: Arc::clone(&link),
            previous: self.releasing.take(),
            id,
        };
        self.underway = Some(Underway {
            id,
            errand,
            device: whom.device,
            device_name: whom.device_name,
            call: whom.call,
            address,
            handle: tokio::spawn(task.run()),
            checking: false,
            link,
        });
        true
    }

    pub(super) async fn errand_lost(&mut self, id: u64) {
        match self.underway.as_ref().filter(|underway| underway.id == id) {
            Some(underway) if underway.errand == Errand::End => {
                self.end_done(id, Err(Failure::Unreachable)).await;
            }
            Some(_) => self.cancel_errand(Failure::Unreachable).await,
            None => {}
        }
    }

    pub(super) fn check_errand(&mut self) {
        let Some(underway) = self.underway.as_mut() else {
            return;
        };
        if underway.checking || self.held.has_call(&underway.device) {
            return;
        }
        underway.checking = true;
        let (bus, events) = (self.bus.clone(), self.events.clone());
        let (id, address) = (underway.id, underway.address.clone());
        tokio::spawn(async move {
            let over = matches!(listed(&bus).await, Ok(parts) if !any_call(&parts, &address));
            events.send(Event::ErrandChecked { id, over }).ok();
        });
    }

    pub(super) async fn errand_checked(&mut self, id: u64, over: bool) {
        let Some(underway) = self.underway.as_mut().filter(|underway| underway.id == id) else {
            return;
        };
        underway.checking = false;
        if over && !self.held.has_call(&underway.device) {
            self.cancel_errand(Failure::Gone).await;
        }
    }

    async fn cancel_errand(&mut self, failure: Failure) {
        let Some(underway) = self.underway.take() else {
            return;
        };
        underway.handle.abort();
        if underway.errand == Errand::Answer {
            self.held
                .noted(&underway.device, &underway.call.key, failure.note());
            self.notice(failure.note(), "").await;
        }
        self.let_go(&underway);
    }

    pub(super) fn let_go(&mut self, underway: &Underway) {
        self.drop_later(&underway.device, &underway.address, underway.link.hold());
    }
}

struct Task {
    bus: Connection,
    events: Events,
    route: BluetoothRoute,
    errand: Errand,
    address: String,
    number: String,
    ringing: bool,
    alone: bool,
    link: Arc<Link>,
    previous: Option<JoinHandle<()>>,
    id: u64,
}

struct Lost {
    id: u64,
    events: Events,
    armed: bool,
}

impl Drop for Lost {
    fn drop(&mut self) {
        if self.armed {
            self.events.send(Event::ErrandLost(self.id)).ok();
        }
    }
}

impl Task {
    async fn run(self) {
        let mut lost = Lost {
            id: self.id,
            events: self.events.clone(),
            armed: true,
        };
        if let Some(previous) = self.previous {
            time::timeout(PREVIOUS_LIMIT, previous).await.ok();
        }
        let (bus, route, link, id) = (&self.bus, &self.route, &self.link, self.id);
        let wanted = Wanted {
            ringing: self.ringing,
            number: &self.number,
            alone: self.alone,
        };
        let done = match self.errand {
            Errand::Answer => Event::Taken {
                id,
                result: hands_free::take(bus, route, &self.address, wanted, link).await,
            },
            Errand::End => Event::EndDone {
                id,
                result: end::end(bus, route, &self.address, wanted, link).await,
            },
        };
        lost.armed = false;
        self.events.send(done).ok();
    }
}
