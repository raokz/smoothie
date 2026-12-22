use std::fs;
use std::path::{Path, PathBuf};

pub use smoothie_hardware_ids::UsbId;

use super::sysfs;

pub const DEVICES: &str = "sys/bus/usb/devices";
pub const VENDOR_FILE: &str = "idVendor";
pub const PRODUCT_FILE: &str = "idProduct";
const ID_GAP: char = ':';
const HEX: u32 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plugged {
    pub folder: PathBuf,
    pub usb: UsbId,
}

impl Plugged {
    #[must_use]
    pub fn interface_drivers(&self) -> Vec<String> {
        let Some(name) = self.folder.file_name().and_then(|name| name.to_str()) else {
            return Vec::new();
        };
        let interface_prefix = format!("{name}{ID_GAP}");
        sysfs::sorted_entries(&self.folder)
            .iter()
            .filter(|child| {
                child
                    .file_name()
                    .and_then(|child| child.to_str())
                    .is_some_and(|child| child.starts_with(&interface_prefix))
            })
            .filter_map(|interface| sysfs::bound_driver(interface))
            .collect()
    }
}

#[must_use]
pub fn plugged_in(root: &Path) -> Vec<Plugged> {
    sysfs::sorted_entries(&root.join(DEVICES))
        .into_iter()
        .filter_map(|folder| {
            let usb = UsbId {
                vendor: hex_file(&folder.join(VENDOR_FILE))?,
                product: hex_file(&folder.join(PRODUCT_FILE))?,
            };
            Some(Plugged { folder, usb })
        })
        .collect()
}

fn hex_file(path: &Path) -> Option<u16> {
    u16::from_str_radix(fs::read_to_string(path).ok()?.trim(), HEX).ok()
}
