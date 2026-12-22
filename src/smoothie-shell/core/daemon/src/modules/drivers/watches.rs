use std::future;
use std::io;

use tokio::time::{self, Instant};

use super::places::Places;
use super::settling::Settling;
use super::trial_file;
use crate::util::state_file_watch::StateFileWatch;
use crate::util::uevent::{self, Uevents};

const DEVICE_CHANGES: [&[u8]; 5] = [
    uevent::USB,
    uevent::ACPI,
    uevent::PCI,
    uevent::BIND,
    uevent::UNBIND,
];
const PACMAN_LOCK: &str = "db.lck";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Watched {
    Trial,
    Catalog,
    Devices,
    Packages,
}

pub(super) struct Watches {
    trial: StateFileWatch,
    off: StateFileWatch,
    catalog: Option<StateFileWatch>,
    pacman: Option<StateFileWatch>,
    uevents: Option<Uevents>,
    settle: Option<Settling>,
}

impl Watches {
    pub(super) fn open(places: &Places) -> io::Result<Watches> {
        Ok(Watches {
            trial: StateFileWatch::new(places.state_folder(), trial_file::TRIAL)?,
            off: StateFileWatch::new(places.state_folder(), trial_file::OFF)?,
            catalog: fetched_catalog_watch(places),
            pacman: StateFileWatch::new(places.pacman_db().to_path_buf(), PACMAN_LOCK)
                .inspect_err(|error| log::info!("drivers: watching pacman's lock: {error}"))
                .ok(),
            uevents: Uevents::open()
                .inspect_err(|error| log::info!("drivers: listening for devices: {error}"))
                .ok(),
            settle: None,
        })
    }

    pub(super) async fn next(&mut self) -> io::Result<Watched> {
        loop {
            tokio::select! {
                changed = self.trial.changed() => return changed.map(|()| Watched::Trial),
                changed = self.off.changed() => return changed.map(|()| Watched::Trial),
                changed = next_change(self.catalog.as_mut()) => {
                    return changed.map(|()| Watched::Catalog);
                }
                changed = next_change(self.pacman.as_mut()) => {
                    changed?;
                    if self.pacman_finished() {
                        return Ok(Watched::Packages);
                    }
                }
                plugged = next_device_change(self.uevents.as_ref()) => {
                    plugged?;
                    self.settle = Some(Settling::after_change(self.settle, Instant::now()));
                }
                () = settled(self.settle.map(|settling| settling.until)) => {
                    self.settle = None;
                    return Ok(Watched::Devices);
                }
            }
        }
    }

    fn pacman_finished(&self) -> bool {
        self.pacman
            .as_ref()
            .is_some_and(|pacman| !pacman.path().exists())
    }
}

fn fetched_catalog_watch(places: &Places) -> Option<StateFileWatch> {
    let folder = places.fetched_catalog_folder()?;
    StateFileWatch::new(folder, smoothie_driver_catalog::PUBLISHED_NAME)
        .inspect_err(|error| log::info!("drivers: watching the fetched catalog: {error}"))
        .ok()
}

pub(super) async fn next_device_change(uevents: Option<&Uevents>) -> io::Result<()> {
    match uevents {
        Some(uevents) => uevents.event_of_any(&DEVICE_CHANGES).await,
        None => future::pending().await,
    }
}

async fn settled(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => time::sleep_until(deadline).await,
        None => future::pending().await,
    }
}

async fn next_change(watch: Option<&mut StateFileWatch>) -> io::Result<()> {
    match watch {
        Some(watch) => watch.changed().await,
        None => future::pending().await,
    }
}
