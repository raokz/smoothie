use std::future;
use std::io;
use std::thread;
use std::time::Duration;

use futures_util::Stream;
use futures_util::StreamExt;
use tokio::sync::oneshot;
use tokio::time;
use tokio::time::Instant;
use zbus::Message;

use crate::firmware::bus;
use crate::firmware::machine;
use crate::firmware::machine::Machine;
use crate::firmware::shown::Firmware;
use crate::firmware::skipped::FailuresFile;

const SETTLE: Duration = Duration::from_millis(500);
const READ_AT_LATEST: Duration = Duration::from_secs(2);
const RETRY_AFTER: Duration = Duration::from_mins(1);
const CHANGE_SIGNALS: [&str; 4] = ["Changed", "DeviceAdded", "DeviceRemoved", "DeviceChanged"];

pub(crate) enum FirmwareNews {
    Read(Firmware),
    WatchEnded,
}

pub(crate) struct FirmwareWatch {
    _stop: oneshot::Sender<()>,
}

impl FirmwareWatch {
    pub(crate) fn started(
        told: impl Fn(FirmwareNews) -> bool + Send + 'static,
    ) -> io::Result<FirmwareWatch> {
        let (stop, stopped) = oneshot::channel();
        thread::Builder::new()
            .name("firmware".to_string())
            .spawn(move || shown_until_stopped(stopped, &told))?;
        Ok(FirmwareWatch { _stop: stop })
    }
}

fn shown_until_stopped(stopped: oneshot::Receiver<()>, told: &dyn Fn(FirmwareNews) -> bool) {
    let landed = |firmware: Firmware| told(FirmwareNews::Read(firmware));
    if machine::is_live_session() {
        landed(Firmware::unavailable());
        told(FirmwareNews::WatchEnded);
        return;
    }
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            log::warn!("firmware updates aren't shown: {error}");
            told(FirmwareNews::WatchEnded);
            return;
        }
    };
    runtime.block_on(async {
        tokio::select! {
            () = shown_after_each_change(&landed) => {
                told(FirmwareNews::WatchEnded);
            }
            _ = stopped => {}
        }
    });
}

async fn shown_after_each_change(landed: &dyn Fn(Firmware) -> bool) {
    let mut changes = match bus::fwupd_changes().await {
        Ok(changes) => Some(changes.filter_map(|signal| future::ready(is_change(&signal)))),
        Err(error) => {
            log::info!("firmware updates are read again only when the Store opens: {error}");
            None
        }
    };
    let mut shown_once = false;
    loop {
        let read = firmware_now().await;
        if let Some(firmware) = &read {
            firmware.waiting().record_in_state_folder();
        }
        let failed = read.is_none();
        let firmware = match read {
            Some(firmware) => Some(firmware),
            None if !shown_once => Some(Firmware::unavailable()),
            None => None,
        };
        if let Some(firmware) = firmware {
            shown_once = true;
            if !landed(firmware) {
                return;
            }
        }
        let next_change = async {
            match changes.as_mut() {
                Some(changes) => settled_after_a_burst(changes).await,
                None if failed => future::pending().await,
                None => false,
            }
        };
        let read_again = if failed {
            time::timeout(RETRY_AFTER, next_change)
                .await
                .unwrap_or(true)
        } else {
            next_change.await
        };
        if !read_again {
            log::info!("fwupd's signals ended; firmware is watched again when the Store opens");
            return;
        }
    }
}

pub(super) async fn firmware_now() -> Option<Firmware> {
    let state = match bus::fwupd_state().await {
        Ok(Some(state)) => state,
        Ok(None) => return Some(Firmware::unavailable()),
        Err(error) => {
            log::warn!("reading firmware updates from fwupd: {error}");
            return None;
        }
    };
    let machine = Machine::read(&state).await;
    let failures = FailuresFile::in_state_folder().failures();
    Some(Firmware::shown(&state, machine, &failures))
}

pub(super) async fn settled_after_a_burst<S: Stream<Item = ()> + Unpin>(changes: &mut S) -> bool {
    if changes.next().await.is_none() {
        return false;
    }
    let read_by = Instant::now() + READ_AT_LATEST;
    loop {
        let quiet_by = (Instant::now() + SETTLE).min(read_by);
        match time::timeout_at(quiet_by, changes.next()).await {
            Err(_) => return true,
            Ok(Some(())) => {}
            Ok(None) => return false,
        }
    }
}

fn is_change(signal: &zbus::Result<Message>) -> Option<()> {
    match signal {
        Ok(signal) => signal
            .header()
            .member()
            .is_some_and(|member| CHANGE_SIGNALS.contains(&member.as_str()))
            .then_some(()),
        Err(error) => {
            log::info!("fwupd's changes: {error}");
            Some(())
        }
    }
}
