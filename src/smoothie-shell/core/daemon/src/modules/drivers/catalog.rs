use smoothie_driver_catalog::Copies;
use smoothie_driver_catalog::Device as CatalogDevice;
use smoothie_driver_catalog::Driver;
use smoothie_driver_catalog::Kind as DriverKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EntryKind {
    Fingerprint,
    Camera,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) driver: Driver,
    pub(super) kind: EntryKind,
}

#[derive(Debug, Default)]
pub(super) struct Catalog {
    pub(super) entries: Vec<Entry>,
}

impl Catalog {
    #[must_use]
    pub(super) fn read(copies: Copies<'_>) -> Catalog {
        let Some(read) = smoothie_driver_catalog::newest_valid(copies) else {
            return Catalog::default();
        };
        for skipped in &read.skipped {
            log::info!("drivers: catalog serial {}: {skipped}", read.catalog.serial);
        }
        Catalog {
            entries: read.catalog.drivers.into_iter().filter_map(entry).collect(),
        }
    }

    #[must_use]
    pub(super) fn entry_for(&self, device: &CatalogDevice) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|entry| entry.driver.devices.contains(device))
    }
}

fn entry(driver: Driver) -> Option<Entry> {
    let kind = match driver.kind {
        DriverKind::Fingerprint => EntryKind::Fingerprint,
        DriverKind::Camera => EntryKind::Camera,
        DriverKind::Network | DriverKind::Bluetooth | DriverKind::Graphics | DriverKind::Sound => {
            return None;
        }
    };
    Some(Entry { driver, kind })
}
