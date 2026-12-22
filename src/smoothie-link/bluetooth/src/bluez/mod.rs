pub(crate) mod advert;
pub(crate) mod agent;
pub(crate) mod app;
pub(crate) mod follow;
pub(crate) mod telephony;

use std::collections::HashMap;

use zbus::Connection;
use zbus::fdo::ObjectManagerProxy;
use zbus::zvariant::OwnedObjectPath;
use zbus::zvariant::OwnedValue;

use crate::shared::AdapterSeen;
use crate::shared::DeviceSeen;

pub const BLUEZ: &str = "org.bluez";
pub(crate) const ADAPTER: &str = "org.bluez.Adapter1";
pub(crate) const DEVICE: &str = "org.bluez.Device1";
pub(crate) const GATT_MANAGER: &str = "org.bluez.GattManager1";
pub const ADVERTISING: &str = "org.bluez.LEAdvertisingManager1";
pub(crate) const AGENT_MANAGER: &str = "org.bluez.AgentManager1";
pub(crate) const TRANSPORT: &str = "org.bluez.MediaTransport1";
pub(crate) const MEDIA_PROFILES: &[&str] = &[
    "0000110a-0000-1000-8000-00805f9b34fb",
    "0000110b-0000-1000-8000-00805f9b34fb",
    "0000110c-0000-1000-8000-00805f9b34fb",
    "0000110e-0000-1000-8000-00805f9b34fb",
];
pub(crate) const CALL_PROFILES: &[&str] = &[
    "00001108-0000-1000-8000-00805f9b34fb",
    "00001112-0000-1000-8000-00805f9b34fb",
    "0000111e-0000-1000-8000-00805f9b34fb",
    "0000111f-0000-1000-8000-00805f9b34fb",
];
pub(crate) const HANDS_FREE_AG: &str = "0000111f-0000-1000-8000-00805f9b34fb";
const CLASSIC_BEARER: &str = "org.bluez.Bearer.BREDR1";
const NETWORK: &str = "org.bluez.Network1";
const NOT_CONNECTED: &str = "org.bluez.Error.NotConnected";
pub(crate) const APP_PATH: &str = "/org/smoothie/Link/hid";
pub(crate) const ADVERT_PATH: &str = "/org/smoothie/Link/hid_advert";
pub(crate) const AGENT_PATH: &str = "/org/smoothie/Link/bluetooth_agent";
const ALREADY_EXISTS: &str = "org.bluez.Error.AlreadyExists";
const DOES_NOT_EXIST: &str = "org.bluez.Error.DoesNotExist";

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.bluez.Error")]
pub(crate) enum BluezError {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    NotPermitted(String),
    NotAuthorized(String),
    InvalidOffset(String),
    NotSupported(String),
    Rejected(String),
    Canceled(String),
}

pub(crate) type Properties = HashMap<String, OwnedValue>;
pub(crate) type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClassicDrop {
    Dropped,
    ProfilesOnly,
}

pub(crate) async fn drop_classic(system: &Connection, device: &str) -> zbus::Result<ClassicDrop> {
    if connected_on(system, device, NETWORK).await.unwrap_or(false) {
        return Ok(ClassicDrop::ProfilesOnly);
    }
    let dropped = system
        .call_method(Some(BLUEZ), device, Some(CLASSIC_BEARER), "Disconnect", &())
        .await;
    match dropped {
        Ok(_) => Ok(ClassicDrop::Dropped),
        Err(zbus::Error::MethodError(name, _, _)) if name.as_str() == NOT_CONNECTED => {
            Ok(ClassicDrop::Dropped)
        }
        Err(error) if has_no_bearers(&error) => Ok(ClassicDrop::ProfilesOnly),
        Err(error) => Err(error),
    }
}

pub(crate) async fn classic_up(system: &Connection, device: &str) -> zbus::Result<bool> {
    connected_on(system, device, CLASSIC_BEARER).await
}

async fn connected_on(system: &Connection, device: &str, interface: &str) -> zbus::Result<bool> {
    let reply = system
        .call_method(
            Some(BLUEZ),
            device,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(interface, "Connected"),
        )
        .await?;
    let value: OwnedValue = reply.body().deserialize()?;
    bool::try_from(value).map_err(zbus::Error::from)
}

pub(crate) async fn disconnect_every_bearer(system: &Connection, device: &str) -> zbus::Result<()> {
    system
        .call_method(Some(BLUEZ), device, Some(DEVICE), "Disconnect", &())
        .await
        .map(|_| ())
}

fn has_no_bearers(error: &zbus::Error) -> bool {
    matches!(
        error,
        zbus::Error::MethodError(name, _, _)
            if matches!(
                name.as_str(),
                "org.freedesktop.DBus.Error.UnknownMethod"
                    | "org.freedesktop.DBus.Error.UnknownInterface"
            )
    )
}

pub(crate) async fn objects(system: &Connection) -> zbus::Result<Objects> {
    managed(system, BLUEZ, "/").await
}

pub(crate) async fn managed(
    connection: &Connection,
    destination: &'static str,
    path: &'static str,
) -> zbus::Result<Objects> {
    let objects = ObjectManagerProxy::builder(connection)
        .destination(destination)?
        .path(path)?
        .build()
        .await?
        .get_managed_objects()
        .await?;
    Ok(objects
        .into_iter()
        .map(|(path, interfaces)| {
            let interfaces = interfaces
                .into_iter()
                .map(|(name, properties)| (name.to_string(), properties))
                .collect();
            (path, interfaces)
        })
        .collect())
}

pub async fn adapter_with(system: &Connection, interface: &str) -> zbus::Result<Option<String>> {
    Ok(objects(system)
        .await?
        .into_iter()
        .find(|(_, interfaces)| interfaces.contains_key(interface))
        .map(|(path, _)| path.to_string()))
}

pub(crate) fn text(properties: &Properties, name: &str) -> Option<String> {
    properties
        .get(name)
        .and_then(|value| String::try_from(value.try_clone().ok()?).ok())
}

pub(crate) fn strings(properties: &Properties, name: &str) -> Option<Vec<String>> {
    properties
        .get(name)
        .and_then(|value| Vec::<String>::try_from(value.try_clone().ok()?).ok())
}

pub(crate) fn flag(properties: &Properties, name: &str) -> Option<bool> {
    properties
        .get(name)
        .and_then(|value| bool::try_from(value).ok())
}

pub(crate) fn adapter_of(objects: &Objects) -> Option<AdapterSeen> {
    let mut adapters: Vec<(&OwnedObjectPath, &Properties)> = objects
        .iter()
        .filter(|(_, interfaces)| interfaces.contains_key(GATT_MANAGER))
        .filter_map(|(path, interfaces)| Some((path, interfaces.get(ADAPTER)?)))
        .collect();
    adapters.sort_by(|left, right| left.0.as_str().cmp(right.0.as_str()));
    let (path, properties) = adapters.first()?;
    Some(AdapterSeen {
        path: path.to_string(),
        address: text(properties, "Address").unwrap_or_default(),
        alias: text(properties, "Alias").unwrap_or_default(),
        powered: flag(properties, "Powered").unwrap_or(true),
    })
}

pub(crate) fn device_seen(properties: &Properties, known: Option<&DeviceSeen>) -> DeviceSeen {
    let mut seen = known.cloned().unwrap_or_default();
    if let Some(address) = text(properties, "Address") {
        seen.address = address;
    }
    if let Some(connected) = flag(properties, "Connected") {
        seen.connected = connected;
    }
    if let Some(bonded) = flag(properties, "Bonded").or_else(|| flag(properties, "Paired")) {
        seen.bonded = bonded;
    }
    if let Some(trusted) = flag(properties, "Trusted") {
        seen.trusted = trusted;
    }
    if let Some(uuids) = strings(properties, "UUIDs") {
        seen.uuids = uuids;
    }
    seen
}

pub(crate) fn transports_of(objects: &Objects) -> Vec<String> {
    objects
        .iter()
        .filter(|(_, interfaces)| interfaces.contains_key(TRANSPORT))
        .map(|(path, _)| path.to_string())
        .collect()
}

pub(crate) fn devices_of(objects: &Objects) -> Vec<(String, DeviceSeen)> {
    objects
        .iter()
        .filter_map(|(path, interfaces)| {
            let properties = interfaces.get(DEVICE)?;
            Some((path.to_string(), device_seen(properties, None)))
        })
        .collect()
}

pub fn tolerate_repeats(call: zbus::Result<zbus::Message>) -> zbus::Result<()> {
    match call {
        Ok(_) => Ok(()),
        Err(zbus::Error::MethodError(name, _, _))
            if name.as_str() == ALREADY_EXISTS || name.as_str() == DOES_NOT_EXIST =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}
