use std::collections::BTreeSet;

use tokio::sync::watch;
use zbus::Connection;

use crate::Bluetooth;
use crate::bluez::BLUEZ;
use crate::bluez::ClassicDrop;
use crate::bluez::DEVICE;
use crate::bluez::HANDS_FREE_AG;
use crate::bluez::classic_up;
use crate::bluez::disconnect_every_bearer;
use crate::bluez::drop_classic;
use crate::shared::DeviceSeen;

const NO_BLUEZ: &str = "Bluetooth isn't running";
const IN_PROGRESS: &str = "org.bluez.Error.InProgress";
const ALREADY_CONNECTED: &str = "org.bluez.Error.AlreadyConnected";
const FAILED: &str = "org.bluez.Error.Failed";
const PAGE_TIMEOUT: &str = "br-connection-page-timeout";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linked {
    Made,
    Busy,
    Already,
    Unanswered,
}

pub(crate) fn can_take(seen: &DeviceSeen, powered: bool) -> bool {
    powered
        && seen.bonded
        && seen.connected
        && seen
            .uuids
            .iter()
            .any(|uuid| uuid.eq_ignore_ascii_case(HANDS_FREE_AG))
}

fn linked_by(name: &str, detail: Option<&str>) -> Option<Linked> {
    match name {
        IN_PROGRESS => Some(Linked::Busy),
        ALREADY_CONNECTED => Some(Linked::Already),
        FAILED if detail.is_some_and(|detail| detail.contains(PAGE_TIMEOUT)) => {
            Some(Linked::Unanswered)
        }
        _ => None,
    }
}

impl Bluetooth {
    #[must_use]
    pub fn address(&self, device: &str) -> Option<String> {
        self.shared
            .hub()
            .routes
            .address_of(device)
            .map(|address| address.to_ascii_uppercase())
    }

    #[must_use]
    pub fn hands_free_ready(&self, device: &str) -> bool {
        self.shared.hub().ready_devices().contains(device)
    }

    #[must_use]
    pub fn hands_free_readiness(&self) -> watch::Receiver<BTreeSet<String>> {
        self.shared.ready()
    }

    pub fn call_here(&self, device: &str, on: bool) {
        let mut hub = self.shared.hub();
        let changed = if on {
            let claims = hub.calling.entry(device.to_owned()).or_default();
            *claims += 1;
            *claims == 1
        } else {
            let left = hub
                .calling
                .get(device)
                .map_or(0, |claims| claims.saturating_sub(1));
            if left > 0 {
                hub.calling.insert(device.to_owned(), left);
                return;
            }
            if let Some(address) = hub.routes.address_of(device) {
                hub.hands_free_hushed.remove(&address.to_ascii_uppercase());
            }
            hub.calling.remove(device).is_some()
        };
        if changed {
            log::info!(
                "{device}'s calls are {} here over Bluetooth",
                if on { "taken" } else { "back on the phone" }
            );
        }
        if changed || !on {
            self.shared.changed(&hub);
        }
    }

    pub async fn connect_hands_free(&self, address: &str) -> zbus::Result<Linked> {
        let (system, path) = self.device_at(address)?;
        match call(system, &path, "ConnectProfile").await {
            Ok(()) => Ok(Linked::Made),
            Err(zbus::Error::MethodError(name, detail, message)) => {
                linked_by(name.as_str(), detail.as_deref())
                    .ok_or(zbus::Error::MethodError(name, detail, message))
            }
            Err(error) => Err(error),
        }
    }

    pub async fn classic_link_up(&self, address: &str) -> zbus::Result<bool> {
        let (system, path) = self.device_at(address)?;
        classic_up(system, &path).await
    }

    pub async fn disconnect_every_bearer(&self, address: &str) -> zbus::Result<()> {
        let (system, path) = self.device_at(address)?;
        disconnect_every_bearer(system, &path).await
    }

    pub async fn disconnect_hands_free(&self, address: &str, made: bool) -> zbus::Result<()> {
        let (system, path) = self.device_at(address)?;
        let allowed = self.shared.hub().sound_allowed(&path);
        let profile_only =
            allowed || drop_classic(system, &path).await? == ClassicDrop::ProfilesOnly;
        if profile_only && made {
            return call(system, &path, "DisconnectProfile").await;
        }
        Ok(())
    }

    fn device_at(&self, address: &str) -> zbus::Result<(&Connection, String)> {
        let path = self.shared.hub().path_of_address(address);
        match (&self.system, path) {
            (Some(system), Some(path)) => Ok((system, path)),
            _ => Err(zbus::Error::Failure(NO_BLUEZ.to_owned())),
        }
    }
}

async fn call(system: &Connection, path: &str, method: &str) -> zbus::Result<()> {
    system
        .call_method(Some(BLUEZ), path, Some(DEVICE), method, &(HANDS_FREE_AG,))
        .await
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phone() -> DeviceSeen {
        DeviceSeen {
            address: "40:DE:00:00:00:01".to_owned(),
            bonded: true,
            connected: true,
            uuids: vec!["0000111F-0000-1000-8000-00805F9B34FB".to_owned()],
            ..DeviceSeen::default()
        }
    }

    #[test]
    fn a_bonded_phone_with_a_hands_free_gateway_can_take_a_call() {
        assert!(can_take(&phone(), true));
    }

    #[test]
    fn no_bond_no_gateway_or_no_power_means_no_call_here() {
        let unbonded = DeviceSeen {
            bonded: false,
            ..phone()
        };
        let silent = DeviceSeen {
            uuids: vec!["0000110a-0000-1000-8000-00805f9b34fb".to_owned()],
            ..phone()
        };
        let away = DeviceSeen {
            connected: false,
            ..phone()
        };
        assert!(!can_take(&away, true));
        assert!(!can_take(&unbonded, true));
        assert!(!can_take(&silent, true));
        assert!(!can_take(&phone(), false));
    }

    #[test]
    fn a_device_busy_with_another_connect_or_linked_already_is_no_failure() {
        assert_eq!(linked_by(IN_PROGRESS, None), Some(Linked::Busy));
        assert_eq!(linked_by(ALREADY_CONNECTED, None), Some(Linked::Already));
        assert_eq!(linked_by(FAILED, None), None);
        assert_eq!(linked_by(FAILED, Some("br-connection-refused")), None);
    }

    #[test]
    fn a_phone_that_does_not_answer_the_page_is_told_apart_from_other_failures() {
        assert_eq!(
            linked_by(FAILED, Some("br-connection-page-timeout")),
            Some(Linked::Unanswered)
        );
    }

    #[test]
    fn the_last_claim_let_go_lets_the_gate_look_at_the_gateway_again() {
        let dir = crate::shared::test_folder("calling");
        let (shared, _channels) = crate::shared::Shared::new(dir.join("bluetooth.json"));
        let bluetooth = Bluetooth {
            shared,
            system: None,
        };
        {
            let mut hub = bluetooth.shared.hub();
            hub.routes.own("40:DE:00:00:00:01", "phone");
            hub.hands_free_hushed.insert("40:DE:00:00:00:01".to_owned());
        }
        bluetooth.call_here("phone", true);
        bluetooth.call_here("phone", true);
        assert!(bluetooth.shared.hub().calling_address("40:DE:00:00:00:01"));
        bluetooth.call_here("phone", false);
        let hub = bluetooth.shared.hub();
        assert!(hub.calling_address("40:DE:00:00:00:01"));
        assert!(!hub.hands_free_hushed.is_empty());
        drop(hub);
        bluetooth.call_here("phone", false);
        bluetooth.call_here("phone", false);
        let hub = bluetooth.shared.hub();
        assert!(!hub.calling_address("40:DE:00:00:00:01"));
        assert!(hub.hands_free_hushed.is_empty());
        drop(hub);
        std::fs::remove_dir_all(&dir).ok();
    }
}
