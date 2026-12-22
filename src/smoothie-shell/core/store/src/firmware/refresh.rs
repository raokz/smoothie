use std::time::Duration;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use zbus::Connection;
use zbus::Proxy;
use zbus::proxy::CacheProperties;

const SYSTEMD: &str = "org.freedesktop.systemd1";
const REFRESH_SERVICE_PATH: &str = "/org/freedesktop/systemd1/unit/fwupd_2drefresh_2eservice";
const SERVICE_INTERFACE: &str = "org.freedesktop.systemd1.Service";
const SUCCEEDED: &str = "success";
const NEVER_EXITED: u64 = 0;
const DOWNLOADED: i32 = 0;

#[derive(Debug)]
pub(super) struct RefreshRun {
    pub(super) result: String,
    pub(super) exited_micros: u64,
    pub(super) status: i32,
}

pub(super) async fn last_successful_refresh(connection: &Connection) -> Option<SystemTime> {
    match last_refresh_run(connection).await {
        Ok(run) => run.succeeded_at(),
        Err(error) => {
            log::debug!("reading when fwupd-refresh.service last ran: {error}");
            None
        }
    }
}

async fn last_refresh_run(connection: &Connection) -> zbus::Result<RefreshRun> {
    let service = zbus::proxy::Builder::<Proxy<'static>>::new(connection)
        .destination(SYSTEMD)?
        .path(REFRESH_SERVICE_PATH)?
        .interface(SERVICE_INTERFACE)?
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    Ok(RefreshRun {
        result: service.get_property("Result").await?,
        exited_micros: service.get_property("ExecMainExitTimestamp").await?,
        status: service.get_property("ExecMainStatus").await?,
    })
}

impl RefreshRun {
    #[must_use]
    pub(super) fn succeeded_at(&self) -> Option<SystemTime> {
        if self.result != SUCCEEDED
            || self.status != DOWNLOADED
            || self.exited_micros == NEVER_EXITED
        {
            return None;
        }
        UNIX_EPOCH.checked_add(Duration::from_micros(self.exited_micros))
    }
}

#[must_use]
pub(super) fn last_checked(
    metadata_written: Option<SystemTime>,
    refreshed: Option<SystemTime>,
) -> Option<SystemTime> {
    let metadata_written = metadata_written?;
    Some(refreshed.map_or(metadata_written, |refreshed| {
        refreshed.max(metadata_written)
    }))
}
