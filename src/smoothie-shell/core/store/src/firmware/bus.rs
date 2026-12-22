use std::collections::HashMap;
use std::future::Future;
use std::time::Duration;

use thiserror::Error;
use tokio::time;
use zbus::Connection;
use zbus::MatchRule;
use zbus::MessageStream;
use zbus::Proxy;
use zbus::message::Type as MessageType;
use zbus::proxy::CacheProperties;
use zbus::zvariant::OwnedValue;

use crate::firmware::device::Device;
use crate::firmware::fields::Fields;
use crate::firmware::history;
use crate::firmware::refresh;
use crate::firmware::release::Release;
use crate::firmware::remotes;
use crate::firmware::shown::FirmwareUpdate;
use crate::firmware::shown::FwupdState;

pub(super) const SERVICE: &str = "org.freedesktop.fwupd";
pub(super) const PATH: &str = "/";
pub(super) const INTERFACE: &str = "org.freedesktop.fwupd";
const SHOW_PROBLEMS: u64 = 1 << 7;
pub(super) const FEATURE_FLAGS: u64 = SHOW_PROBLEMS;
const READ_WITHIN: Duration = Duration::from_mins(2);
const QUEUED_SIGNALS: usize = 64;
const NOT_THERE: [&str; 2] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
];
const COULD_NOT_START: &str = "org.freedesktop.DBus.Error.Spawn.";
const NOTHING_FOUND: [&str; 3] = [
    "org.freedesktop.fwupd.NothingToDo",
    "org.freedesktop.fwupd.NotSupported",
    "org.freedesktop.fwupd.NotFound",
];

type Records = Vec<HashMap<String, OwnedValue>>;

#[derive(Debug, Error)]
pub(super) enum ReadError {
    #[error("{0}")]
    Bus(#[from] zbus::Error),
    #[error("fwupd didn't answer within {0:?}")]
    TimedOut(Duration),
}

pub(super) async fn fwupd_state() -> Result<Option<FwupdState>, ReadError> {
    answered_in_time(fwupd_state_now()).await
}

pub(super) async fn answered_in_time<T, E>(
    asked: impl Future<Output = Result<T, E>>,
) -> Result<T, ReadError>
where
    ReadError: From<E>,
{
    let answer = time::timeout(READ_WITHIN, asked)
        .await
        .map_err(|_| ReadError::TimedOut(READ_WITHIN))?;
    Ok(answer?)
}

async fn fwupd_state_now() -> Result<Option<FwupdState>, ReadError> {
    let connection = Connection::system().await?;
    let fwupd = fwupd_proxy(&connection).await?;
    match fwupd
        .call::<_, _, ()>("SetFeatureFlags", &(FEATURE_FLAGS,))
        .await
    {
        Err(error) if is_not_there(&error) => return Ok(None),
        told => told?,
    }
    let devices: Vec<Device> = fields_of(fwupd.call("GetDevices", &()).await?)
        .iter()
        .filter_map(Device::from_fields)
        .collect();
    let mut updates = Vec::new();
    let updatable = devices.iter().filter(|device| device.is_updatable());
    for device in updatable {
        if let Some(release) = newest_release(&fwupd, device).await {
            updates.push(FirmwareUpdate {
                device: device.clone(),
                release,
            });
        }
    }
    let remotes = fields_of(fwupd.call("GetRemotes", &()).await?);
    let history = answered_or_nothing(fwupd.call("GetHistory", &()).await)?;
    let metadata_written = remotes::lvfs_checked(&remotes);
    let refreshed = match metadata_written {
        Some(_) => refresh::last_successful_refresh(&connection).await,
        None => None,
    };
    Ok(Some(FwupdState {
        devices,
        updates,
        checked: refresh::last_checked(metadata_written, refreshed),
        last_result: history::last_result(&fields_of(history)),
    }))
}

pub(super) async fn fwupd_proxy(connection: &Connection) -> zbus::Result<Proxy<'static>> {
    zbus::proxy::Builder::<Proxy<'static>>::new(connection)
        .destination(SERVICE)?
        .path(PATH)?
        .interface(INTERFACE)?
        .cache_properties(CacheProperties::No)
        .build()
        .await
}

async fn newest_release(fwupd: &Proxy<'_>, device: &Device) -> Option<Release> {
    offered_release(fwupd, &device.id)
        .await
        .inspect_err(|error| log::info!("fwupd's updates for {}: {error}", device.name))
        .ok()
        .flatten()
}

pub(super) async fn offered_release(
    fwupd: &Proxy<'_>,
    device_id: &str,
) -> zbus::Result<Option<Release>> {
    let releases = answered_or_nothing(fwupd.call("GetUpgrades", &(device_id,)).await)?;
    Ok(fields_of(releases).iter().find_map(Release::from_fields))
}

pub(super) fn answered_or_nothing(answer: zbus::Result<Records>) -> zbus::Result<Records> {
    match answer {
        Err(zbus::Error::MethodError(name, _, _)) if NOTHING_FOUND.contains(&name.as_str()) => {
            Ok(Vec::new())
        }
        other => other,
    }
}

fn fields_of(records: Records) -> Vec<Fields> {
    records.into_iter().map(Fields::from).collect()
}

pub(super) fn is_not_there(error: &zbus::Error) -> bool {
    let zbus::Error::MethodError(name, _, _) = error else {
        return false;
    };
    NOT_THERE.contains(&name.as_str()) || name.as_str().starts_with(COULD_NOT_START)
}

pub(super) async fn fwupd_changes() -> zbus::Result<MessageStream> {
    let connection = Connection::system().await?;
    let rule = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender(SERVICE)?
        .path(PATH)?
        .interface(INTERFACE)?
        .build();
    MessageStream::for_match_rule(rule, &connection, Some(QUEUED_SIGNALS)).await
}
