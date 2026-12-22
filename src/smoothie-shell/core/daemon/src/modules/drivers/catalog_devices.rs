use std::cmp::Ordering;

use smoothie_driver_catalog::Device as CatalogDevice;
use smoothie_driver_catalog::Driver;
use smoothie_driver_catalog::Stock;

use super::attached::Attached;
use super::catalog::{Entry, EntryKind};
use super::choice::{Action, Choice, PackageChange, Restart, Source};
use super::devices::{Device, Kind};
use super::facts::Facts;
use crate::util::fingerprint_readers::ReaderKind;

const BUILTIN: &str = "builtin";
const NO_DRIVER: &str = "No driver";
const STANDARD_LABEL: &str = "Standard driver";
const BUILT_IN_LABEL: &str = "Built-in driver";
const STANDARD_NOW: &str = "The standard driver supports this device now.";
const LIBFPRINT_LACKS: &str = "The fingerprint driver Smoothie comes with (libfprint), which doesn't support this reader yet.";
const KERNEL_LACKS: &str = "The kernel's own drivers, which don't support this camera yet.";
const READER_DRIVER: &str = "A driver that adds this reader to the fingerprint driver.";
const CAMERA_DRIVER: &str = "A driver that makes this camera work.";
const STOCK_IN_AN_UPDATE: &str = "A system update adds support for this device.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    Missing,
    Installed,
    Retired,
    StockInAnUpdate,
}

struct Offer<'facts> {
    entry: &'facts Entry,
    attached: &'facts Attached,
    standing: Standing,
}

impl<'facts> Offer<'facts> {
    fn of(facts: &'facts Facts, attached: &'facts Attached) -> Option<Offer<'facts>> {
        let entry = facts.catalog.entry_for(&attached.id)?;
        Some(Offer {
            standing: standing(facts, attached, &entry.driver)?,
            entry,
            attached,
        })
    }

    fn installed(&self) -> bool {
        matches!(self.standing, Standing::Installed | Standing::Retired)
    }

    fn retired(&self) -> bool {
        self.standing == Standing::Retired
    }

    fn label(&self) -> String {
        format!("{} driver", self.entry.driver.name)
    }

    fn install(&self, facts: &Facts) -> PackageChange {
        PackageChange::Install(missing(facts, &self.entry.driver.packages))
    }

    fn removal(&self, facts: &Facts) -> PackageChange {
        let stock = missing(facts, &self.entry.driver.replaces);
        if stock.is_empty() {
            let ours = self
                .entry
                .driver
                .packages
                .iter()
                .filter(|name| facts.installed.has(name))
                .cloned()
                .collect();
            return PackageChange::Remove(ours);
        }
        PackageChange::Install(stock)
    }

    fn builtin_in_use(&self) -> bool {
        match &self.entry.driver.stock {
            Stock::Module { stock, .. } => self.attached.is_bound_to(stock),
            Stock::Libfprint => false,
        }
    }

    fn offered_in_use(&self) -> bool {
        match &self.entry.driver.stock {
            Stock::Module { offered, .. } => self.attached.is_bound_to(offered),
            Stock::Libfprint => self.installed(),
        }
    }

    fn restart(&self, facts: &Facts) -> Restart {
        let Stock::Module { offered, .. } = &self.entry.driver.stock else {
            return Restart::None;
        };
        let newest_install = self
            .entry
            .driver
            .packages
            .iter()
            .filter_map(|name| facts.installed.package(name))
            .map(|package| package.installed_at)
            .max()
            .filter(|_| self.installed());
        Restart::of_module(
            newest_install,
            facts.machine.booted_at,
            self.attached.is_bound_to(offered),
        )
    }
}

#[must_use]
pub(super) fn devices(facts: &Facts) -> Vec<Device> {
    facts
        .attached
        .iter()
        .filter_map(|attached| Offer::of(facts, attached))
        .map(|offer| device(facts, &offer))
        .collect()
}

fn device(facts: &Facts, offer: &Offer<'_>) -> Device {
    let waits_for_update = offer.standing == Standing::StockInAnUpdate;
    Device {
        id: offer.attached.device_id.clone(),
        kind: group(offer.entry.kind),
        name: offer.entry.driver.name.clone(),
        driver: driver_line(offer),
        note: waits_for_update.then_some(STOCK_IN_AN_UPDATE),
        choices: if waits_for_update {
            Vec::new()
        } else {
            vec![builtin(facts, offer), offered(facts, offer)]
        },
    }
}

fn builtin(facts: &Facts, offer: &Offer<'_>) -> Choice {
    let (label, lacks) = match offer.entry.kind {
        EntryKind::Fingerprint => (STANDARD_LABEL, LIBFPRINT_LACKS),
        EntryKind::Camera => (BUILT_IN_LABEL, KERNEL_LACKS),
    };
    let installed = offer
        .entry
        .driver
        .replaces
        .iter()
        .all(|name| facts.installed.has(name));
    Choice {
        id: BUILTIN.into(),
        label: label.into(),
        why: String::from(if offer.retired() { STANDARD_NOW } else { lacks }),
        link: None,
        warn: None,
        in_use: offer.builtin_in_use(),
        installed,
        source: if offer.retired() {
            Source::PartOfSmoothieAgain
        } else {
            Source::PartOfSmoothie
        },
        restart: Restart::None,
        action: offer.installed().then_some(Action::Use),
        unavailable: None,
        title: if offer.installed() {
            offer.label()
        } else {
            label.to_string()
        },
        change: offer.installed().then(|| offer.removal(facts)),
    }
}

fn offered(facts: &Facts, offer: &Offer<'_>) -> Choice {
    let label = offer.label();
    let installed = offer.installed();
    Choice {
        id: offer.entry.driver.id.clone(),
        why: String::from(match offer.entry.kind {
            EntryKind::Fingerprint => READER_DRIVER,
            EntryKind::Camera => CAMERA_DRIVER,
        }),
        link: Some(offer.entry.driver.why.clone()),
        warn: None,
        in_use: offer.offered_in_use(),
        installed,
        source: if offer.retired() {
            Source::Offered
        } else {
            Source::Recommended
        },
        restart: offer.restart(facts),
        action: Some(if installed {
            Action::Remove
        } else {
            Action::Install
        }),
        unavailable: None,
        change: Some(if installed {
            offer.removal(facts)
        } else {
            offer.install(facts)
        }),
        title: label.clone(),
        label,
    }
}

fn driver_line(offer: &Offer<'_>) -> String {
    if offer.installed() {
        return offer.label();
    }
    let attached = offer.attached;
    match (offer.entry.kind, &attached.id, attached.drivers.first()) {
        (EntryKind::Camera, CatalogDevice::Pci(_) | CatalogDevice::Acpi(_), Some(module)) => {
            format!("Built-in driver ({module})")
        }
        (EntryKind::Fingerprint | EntryKind::Camera, _, _) => NO_DRIVER.to_string(),
    }
}

fn standing(facts: &Facts, attached: &Attached, driver: &Driver) -> Option<Standing> {
    let stock = driver.stock_package();
    let stock_in_repo = stock_reached(driver, stock.and_then(|name| facts.repo.version(name)));
    let installed = driver.packages.iter().all(|name| facts.installed.has(name));
    if installed {
        return Some(if stock_in_repo {
            Standing::Retired
        } else {
            Standing::Installed
        });
    }
    if stock_covers(facts, attached, &driver.stock) {
        return None;
    }
    if stock_in_repo {
        let stock_here = stock
            .and_then(|name| facts.installed.package(name))
            .map(|package| package.version.as_str());
        return (!stock_reached(driver, stock_here)).then_some(Standing::StockInAnUpdate);
    }
    missing(facts, &driver.packages)
        .iter()
        .all(|name| facts.repo.has(name))
        .then_some(Standing::Missing)
}

fn stock_covers(facts: &Facts, attached: &Attached, stock: &Stock) -> bool {
    match (stock, &attached.id) {
        (Stock::Libfprint, CatalogDevice::Usb(usb)) => {
            facts.known_readers.kind_of(*usb) == ReaderKind::Supported
        }
        (Stock::Libfprint, CatalogDevice::Pci(_) | CatalogDevice::Acpi(_)) => false,
        (Stock::Module { stock, .. }, _) => attached.is_bound_to(stock),
    }
}

fn stock_reached(driver: &Driver, stock_version: Option<&str>) -> bool {
    let (Some(from), Some(version)) = (driver.stock_from.as_deref(), stock_version) else {
        return false;
    };
    smoothie_pacman::vercmp(version, from) != Ordering::Less
}

fn missing(facts: &Facts, names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| !facts.installed.has(name))
        .cloned()
        .collect()
}

fn group(kind: EntryKind) -> Kind {
    match kind {
        EntryKind::Fingerprint => Kind::Fingerprint,
        EntryKind::Camera => Kind::Camera,
    }
}
