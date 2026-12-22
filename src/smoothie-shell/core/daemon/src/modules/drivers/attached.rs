use std::collections::HashSet;
use std::path::Path;

use smoothie_driver_catalog::Device as CatalogDevice;
use smoothie_hardware_ids::AcpiHid;

use super::catalog::Catalog;
use super::pci_function::{self, PciFunction};
use crate::util::pci;
use crate::util::sysfs;
use crate::util::usb;

const ACPI_DEVICES: &str = "sys/bus/acpi/devices";
const HID_FILE: &str = "hid";
const STATUS_FILE: &str = "status";
const PRESENT_BIT: i64 = 1;
const PHYSICAL_NODE: &str = "physical_node";
const USB_PREFIX: &str = "usb:";
const ACPI_PREFIX: &str = "acpi:";
const MODULE_NAME_GAPS: [u8; 2] = *b"-_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Attached {
    pub(super) id: CatalogDevice,
    pub(super) device_id: String,
    pub(super) drivers: Vec<String>,
}

impl Attached {
    #[must_use]
    pub(super) fn is_bound_to(&self, module: &str) -> bool {
        self.drivers
            .iter()
            .any(|driver| same_module(driver, module))
    }
}

#[must_use]
pub(super) fn attached(root: &Path) -> Vec<Attached> {
    let plugged = usb::plugged_in(root).into_iter().map(|plugged| Attached {
        device_id: format!("{USB_PREFIX}{}", plugged.usb),
        drivers: plugged.interface_drivers(),
        id: CatalogDevice::Usb(plugged.usb),
    });
    let mut found: Vec<Attached> = plugged
        .chain(pci_functions(root))
        .chain(acpi_devices(root))
        .collect();
    let mut seen = HashSet::new();
    found.retain(|attached| seen.insert(attached.device_id.clone()));
    found
}

#[must_use]
pub(super) fn catalog_matches(
    root: &Path,
    catalog: &Catalog,
    grouped: &[PciFunction],
) -> Vec<Attached> {
    if catalog.entries.is_empty() {
        return Vec::new();
    }
    let grouped: HashSet<String> = grouped
        .iter()
        .map(|function| pci_function::id_of(&function.address))
        .collect();
    let mut found = attached(root);
    found.retain(|attached| {
        !grouped.contains(&attached.device_id) && catalog.entry_for(&attached.id).is_some()
    });
    found
}

fn pci_functions(root: &Path) -> Vec<Attached> {
    sysfs::sorted_entries(&root.join(pci::FUNCTIONS))
        .into_iter()
        .filter_map(|folder| {
            let address = folder.file_name()?.to_str()?;
            Some(Attached {
                id: CatalogDevice::Pci(pci::id_of(&folder)?),
                device_id: pci_function::id_of(address),
                drivers: sysfs::bound_driver(&folder).into_iter().collect(),
            })
        })
        .collect()
}

fn acpi_devices(root: &Path) -> Vec<Attached> {
    sysfs::sorted_entries(&root.join(ACPI_DEVICES))
        .into_iter()
        .filter(|folder| present(folder))
        .filter_map(|folder| {
            let hid: AcpiHid = sysfs::text(&folder.join(HID_FILE))?.parse().ok()?;
            let driver = sysfs::bound_driver(&folder)
                .or_else(|| sysfs::bound_driver(&folder.join(PHYSICAL_NODE)));
            Some(Attached {
                device_id: format!("{ACPI_PREFIX}{hid}"),
                id: CatalogDevice::Acpi(hid),
                drivers: driver.into_iter().collect(),
            })
        })
        .collect()
}

fn present(folder: &Path) -> bool {
    match sysfs::int(&folder.join(STATUS_FILE)) {
        Some(status) => status & PRESENT_BIT != 0,
        None => true,
    }
}

fn same_module(one: &str, other: &str) -> bool {
    let gap_blind = |byte: u8| {
        if MODULE_NAME_GAPS.contains(&byte) {
            b'_'
        } else {
            byte
        }
    };
    one.bytes().map(gap_blind).eq(other.bytes().map(gap_blind))
}
