use std::time::Duration;

use tokio::time;
use tokio::time::Instant;
use zbus::Connection;

use super::Actor;
use super::call::DeviceCall;
use super::errand::Errand;
use super::errand::Whom;
use super::hands_free;
use super::hands_free::Failure;
use super::hands_free::Link;
use super::hands_free::Seen;
use super::lines::Wanted;
use super::lines::gateway_of;
use super::lines::has_gateway;
use super::lines::listed;
use super::transport;
use crate::bluetooth::BluetoothRoute;

const END_LIMIT: Duration = Duration::from_secs(8);
const CLOSING_LIMIT: Duration = Duration::from_secs(3);

pub(super) struct Closing {
    pub(super) device: String,
    pub(super) key: String,
    pub(super) until: Instant,
}

pub(super) async fn closing_due(until: Option<Instant>) {
    match until {
        Some(until) => time::sleep_until(until).await,
        None => std::future::pending().await,
    }
}

pub(super) async fn end(
    bus: &Connection,
    route: &BluetoothRoute,
    address: &str,
    wanted: Wanted<'_>,
    link: &Link,
) -> Result<(), Failure> {
    let result = hung_up(bus, route, address, wanted, link).await;
    if let Err(failure) = result {
        log::warn!("a call could not be ended from the laptop over Bluetooth: {failure:?}");
    }
    result
}

async fn hung_up(
    bus: &Connection,
    route: &BluetoothRoute,
    address: &str,
    wanted: Wanted<'_>,
    link: &Link,
) -> Result<(), Failure> {
    let deadline = Instant::now() + END_LIMIT;
    let mut listing = hands_free::watched(bus).await?;
    let parts = listed(bus).await.unwrap_or_default();
    if !has_gateway(&parts, address) {
        hands_free::connect(route, address, deadline, link).await?;
        let gateway = hands_free::shows(bus, &mut listing, deadline, |parts| {
            gateway_of(parts, address)
        })
        .await
        .ok_or(Failure::Unreachable)?;
        if let Err(error) = transport::set_reject(bus, &gateway, true).await {
            log::warn!("{error}");
        }
    }
    let Seen::AsWanted(found) =
        hands_free::call_shows(bus, &mut listing, address, wanted, deadline).await?
    else {
        return Err(Failure::Elsewhere);
    };
    hands_free::hang_up_call(bus, &found)
        .await
        .map_err(|error| {
            log::warn!("the call was not ended over Bluetooth: {error}");
            Failure::Unreachable
        })
}

impl Actor {
    pub(super) fn ends_over_bluetooth(
        &mut self,
        device: &str,
        call: &DeviceCall,
        name: &str,
    ) -> bool {
        let ready = self.here.is_none()
            && self.underway.is_none()
            && call.ends_hands_free(self.hands_free_ready(device));
        let whom = Whom {
            device: device.to_owned(),
            device_name: name.to_owned(),
            call: call.clone(),
        };
        ready && self.start(Errand::End, whom)
    }

    pub(super) fn closes(&mut self, device: &str, key: &str) {
        self.closing = self.held.has_key(device, key).then(|| Closing {
            device: device.to_owned(),
            key: key.to_owned(),
            until: Instant::now() + CLOSING_LIMIT,
        });
    }

    pub(super) fn forget_closed(&mut self) {
        self.closing
            .take_if(|closing| !self.held.has_key(&closing.device, &closing.key));
    }

    pub(super) async fn end_done(&mut self, id: u64, result: Result<(), Failure>) {
        let Some(underway) = self.underway.take_if(|underway| underway.id == id) else {
            return;
        };
        self.let_go(&underway);
        let Err(failure) = result else {
            self.closes(&underway.device, &underway.call.key);
            return;
        };
        if !failure.is_noted() {
            return;
        }
        let still = self
            .held
            .call(&underway.device, &underway.call.key)
            .is_some_and(|now| now.phase == underway.call.phase);
        if still {
            self.held
                .noted(&underway.device, &underway.call.key, failure.note());
            self.notice(failure.note(), "").await;
        }
    }
}
