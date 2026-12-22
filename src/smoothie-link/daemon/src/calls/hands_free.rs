use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use smoothie_link_bluetooth::Linked;
use tokio::task::JoinHandle;
use tokio::time;
use tokio::time::Instant;
use zbus::Connection;

use super::answer::answer;
use super::answer::sound_here;
use super::call::DeviceCall;
use super::lines::Found;
use super::lines::Part;
use super::lines::Wanted;
use super::lines::has_gateway;
use super::lines::listed;
use super::transport;
use super::transport::Listing;
use super::uplink;
use super::words;
use crate::bluetooth::BluetoothRoute;

const REACH_LIMIT: Duration = Duration::from_secs(15);
const BUSY_RETRY: Duration = Duration::from_millis(500);
const STUCK_AFTER: Duration = Duration::from_secs(6);
const CLEAR_SETTLE: Duration = Duration::from_millis(1500);
const PAGE_LIMIT: Duration = Duration::from_secs(5);
pub(super) const DROP_LIMIT: Duration = Duration::from_secs(5);
const LISTING_LIMIT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Failure {
    Unreachable,
    SoundStayed,
    Gone,
    OnPhone,
    Elsewhere,
}

impl Failure {
    pub(super) fn is_noted(self) -> bool {
        self != Self::Elsewhere
    }

    pub(super) fn note(self) -> &'static str {
        match self {
            Self::Unreachable => words::NO_LINK_NOTE,
            Self::SoundStayed => words::SOUND_STAYED_NOTE,
            Self::Gone => words::ENDED_FIRST_NOTE,
            Self::OnPhone => words::ONLY_ON_PHONE_NOTE,
            Self::Elsewhere => words::ANSWERED_ON_PHONE_NOTE,
        }
    }
}

pub(super) struct Here {
    pub(super) device: String,
    pub(super) device_name: String,
    pub(super) key: String,
    pub(super) call: DeviceCall,
    pub(super) address: String,
    pub(super) found: Found,
    pub(super) muted: bool,
    pub(super) hold: Hold,
    pub(super) generation: u64,
    pub(super) watcher: Option<JoinHandle<()>>,
}

impl Here {
    pub(super) fn is(&self, generation: u64) -> bool {
        self.generation == generation
    }
}

impl Drop for Here {
    fn drop(&mut self) {
        if let Some(watcher) = &self.watcher {
            watcher.abort();
        }
    }
}

pub(crate) struct Taken {
    pub(crate) found: Found,
    pub(crate) hold: Hold,
}

#[derive(Default)]
pub(super) struct Link {
    made: AtomicBool,
    maybe: AtomicBool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    Nothing,
    Asked,
    Made,
}

impl Link {
    pub(super) fn hold(&self) -> Hold {
        if self.made.load(Ordering::Relaxed) {
            Hold::Made
        } else if self.maybe.load(Ordering::Relaxed) {
            Hold::Asked
        } else {
            Hold::Nothing
        }
    }
}

pub(super) async fn take(
    bus: &Connection,
    route: &BluetoothRoute,
    address: &str,
    wanted: Wanted<'_>,
    link: &Link,
) -> Result<Taken, Failure> {
    let found = attempt(bus, address, wanted, route, link)
        .await
        .inspect_err(|failure| {
            log::warn!("a call could not be taken on the laptop: {failure:?}");
        })?;
    Ok(Taken {
        found,
        hold: link.hold(),
    })
}

pub(super) async fn drop_link(route: &BluetoothRoute, device: &str, address: &str, hold: Hold) {
    if hold != Hold::Nothing {
        let dropped = route.disconnect_hands_free(address, hold == Hold::Made);
        match time::timeout(DROP_LIMIT, dropped).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => log::warn!("dropping the hands-free link failed: {error}"),
            Err(_) => log::warn!("dropping the hands-free link took too long"),
        }
    }
    route.call_here(device, false);
}

trait Dials {
    async fn connect(&self) -> zbus::Result<Linked>;
    async fn classic_up(&self) -> bool;
    async fn clear(&self);
}

struct Phone<'a> {
    route: &'a BluetoothRoute,
    address: &'a str,
}

impl Dials for Phone<'_> {
    async fn connect(&self) -> zbus::Result<Linked> {
        self.route.connect_hands_free(self.address).await
    }

    async fn classic_up(&self) -> bool {
        self.route
            .classic_link_up(self.address)
            .await
            .unwrap_or(true)
    }

    async fn clear(&self) {
        log::warn!(
            "BlueZ stayed busy with a phone it has no classic link to; disconnecting the phone once to clear that"
        );
        if let Err(error) = self.route.disconnect_every_bearer(self.address).await {
            log::warn!("the phone was not disconnected: {error}");
        }
    }
}

pub(super) async fn connect(
    route: &BluetoothRoute,
    address: &str,
    deadline: Instant,
    link: &Link,
) -> Result<(), Failure> {
    link.maybe.store(true, Ordering::Relaxed);
    let phone = Phone { route, address };
    match time::timeout_at(deadline, linked(&phone, deadline)).await {
        Ok(Ok(Linked::Made)) => {
            link.made.store(true, Ordering::Relaxed);
            link.maybe.store(false, Ordering::Relaxed);
            Ok(())
        }
        Ok(Ok(Linked::Already)) => {
            link.maybe.store(false, Ordering::Relaxed);
            Ok(())
        }
        Ok(Ok(Linked::Busy)) => {
            log::warn!(
                "BlueZ stayed busy with the phone's classic link, so no hands-free link was made"
            );
            Err(Failure::Unreachable)
        }
        Ok(Ok(Linked::Unanswered)) => {
            log::warn!("the phone did not answer over classic Bluetooth");
            link.maybe.store(false, Ordering::Relaxed);
            Err(Failure::Unreachable)
        }
        Ok(Err(error)) => {
            log::warn!("the hands-free connection failed: {error}");
            link.maybe.store(false, Ordering::Relaxed);
            Err(Failure::Unreachable)
        }
        Err(_) => {
            log::warn!("the hands-free connection took too long");
            Err(Failure::Unreachable)
        }
    }
}

async fn linked(phone: &impl Dials, deadline: Instant) -> zbus::Result<Linked> {
    let mut busy_since: Option<Instant> = None;
    let mut cleared = false;
    loop {
        let linked = phone.connect().await?;
        let wait = match linked {
            Linked::Made | Linked::Already => return Ok(linked),
            Linked::Unanswered => {
                busy_since = None;
                Duration::ZERO
            }
            Linked::Busy => {
                let since = *busy_since.get_or_insert_with(Instant::now);
                let worth_it = Instant::now() + CLEAR_SETTLE + PAGE_LIMIT <= deadline;
                let stuck = !cleared && worth_it && since.elapsed() >= STUCK_AFTER;
                if stuck && !phone.classic_up().await {
                    cleared = true;
                    busy_since = None;
                    phone.clear().await;
                    CLEAR_SETTLE
                } else {
                    BUSY_RETRY
                }
            }
        };
        if Instant::now() + wait >= deadline {
            return Ok(linked);
        }
        time::sleep(wait).await;
    }
}

pub(super) async fn shows<T>(
    bus: &Connection,
    listing: &mut Listing,
    deadline: Instant,
    look: impl Fn(&[Part]) -> Option<T>,
) -> Option<T> {
    let mut parts = listed(bus).await.unwrap_or_default();
    loop {
        if let Some(seen) = look(&parts) {
            return Some(seen);
        }
        let more = time::timeout_at(deadline, listing.changes()).await;
        if !matches!(more, Ok(true)) {
            return None;
        }
        parts = listed(bus).await.unwrap_or(parts);
    }
}

enum Shown {
    Seen(Seen),
    Gateway,
}

pub(super) enum Seen {
    AsWanted(Found),
    Answered(Found),
}

fn shown(parts: &[Part], address: &str, wanted: Wanted<'_>) -> Option<Shown> {
    if let Some(found) = wanted.find(parts, address) {
        return Some(Shown::Seen(Seen::AsWanted(found)));
    }
    if let Some(found) = wanted.answered_since(parts, address) {
        return Some(Shown::Seen(Seen::Answered(found)));
    }
    has_gateway(parts, address).then_some(Shown::Gateway)
}

pub(super) async fn call_shows(
    bus: &Connection,
    listing: &mut Listing,
    address: &str,
    wanted: Wanted<'_>,
    deadline: Instant,
) -> Result<Seen, Failure> {
    let linked = shows(bus, listing, deadline, |parts| {
        shown(parts, address, wanted)
    });
    let call = |parts: &[Part]| {
        shown(parts, address, wanted).filter(|shown| !matches!(shown, Shown::Gateway))
    };
    let seen = match linked.await {
        None => return Err(Failure::Unreachable),
        Some(Shown::Gateway) => {
            let listed_by = deadline.min(Instant::now() + LISTING_LIMIT);
            shows(bus, listing, listed_by, call).await
        }
        seen => seen,
    };
    match seen {
        Some(Shown::Seen(seen)) => Ok(seen),
        Some(Shown::Gateway) | None => Err(Failure::OnPhone),
    }
}

pub(super) async fn watched(bus: &Connection) -> Result<Listing, Failure> {
    Listing::watch(bus).await.map_err(|error| {
        log::warn!("the hands-free calls can't be watched: {error}");
        Failure::Unreachable
    })
}

async fn attempt(
    bus: &Connection,
    address: &str,
    wanted: Wanted<'_>,
    route: &BluetoothRoute,
    link: &Link,
) -> Result<Found, Failure> {
    let deadline = Instant::now() + REACH_LIMIT;
    let mut listing = watched(bus).await?;
    let parts = listed(bus).await.unwrap_or_default();
    if wanted.find(&parts, address).is_none() && !has_gateway(&parts, address) {
        connect(route, address, deadline, link).await?;
    }
    let found = match call_shows(bus, &mut listing, address, wanted, deadline).await? {
        Seen::AsWanted(found) => {
            answer(bus, &found).await?;
            found
        }
        Seen::Answered(found) => {
            sound_here(bus, &found).await?;
            found
        }
    };
    if let Err(error) = uplink::set_muted(address, false).await {
        log::debug!("the laptop's mic was not unmuted at the start: {error}");
    }
    Ok(found)
}

pub(super) async fn hang_up_call(bus: &Connection, found: &Found) -> Result<(), String> {
    transport::call_of(bus, &found.call, "Hangup").await
}

#[cfg(test)]
mod tests;
