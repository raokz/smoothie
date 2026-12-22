use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use super::usb::UsbId;

pub const KNOWN_READERS: &str = "usr/lib/udev/hwdb.d/60-autosuspend-libfprint-2.hwdb";
const SUPPORTED_HEADING: &str = "# Supported by";
const UNSUPPORTED_HEADING: &str = "# Known unsupported devices";
const MATCH_PREFIX: &str = "usb:v";
const PRODUCT_MARK: char = 'p';
const HEX_DIGITS: usize = 4;
const HEX: u32 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReaderKind {
    #[default]
    None,
    Supported,
    Unsupported,
}

impl ReaderKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ReaderKind::None => "none",
            ReaderKind::Supported => "supported",
            ReaderKind::Unsupported => "unsupported",
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct KnownReaders {
    modified: Option<SystemTime>,
    supported: HashSet<UsbId>,
    unsupported: HashSet<UsbId>,
}

impl KnownReaders {
    #[must_use]
    pub fn read(root: &Path, kept: Option<Arc<KnownReaders>>) -> Arc<KnownReaders> {
        let hwdb = root.join(KNOWN_READERS);
        let modified = fs::metadata(&hwdb).and_then(|file| file.modified()).ok();
        if let Some(kept) = kept.filter(|kept| kept.modified == modified) {
            return kept;
        }
        let mut known = KnownReaders::parse(&fs::read_to_string(&hwdb).unwrap_or_default());
        known.modified = modified;
        Arc::new(known)
    }

    #[must_use]
    pub fn kind_of(&self, usb: UsbId) -> ReaderKind {
        if self.supported.contains(&usb) {
            ReaderKind::Supported
        } else if self.unsupported.contains(&usb) {
            ReaderKind::Unsupported
        } else {
            ReaderKind::None
        }
    }

    fn parse(hwdb: &str) -> KnownReaders {
        let mut known = KnownReaders::default();
        let mut kind = ReaderKind::None;
        for line in hwdb.lines() {
            if line.starts_with(SUPPORTED_HEADING) {
                kind = ReaderKind::Supported;
            } else if line.starts_with(UNSUPPORTED_HEADING) {
                kind = ReaderKind::Unsupported;
            } else if let Some(usb) = matched_id(line) {
                match kind {
                    ReaderKind::Supported => known.supported.insert(usb),
                    ReaderKind::Unsupported => known.unsupported.insert(usb),
                    ReaderKind::None => false,
                };
            }
        }
        known
    }
}

fn matched_id(line: &str) -> Option<UsbId> {
    let ids = line.strip_prefix(MATCH_PREFIX)?;
    let (vendor, rest) = ids.split_at_checked(HEX_DIGITS)?;
    let product = rest.strip_prefix(PRODUCT_MARK)?.get(..HEX_DIGITS)?;
    Some(UsbId {
        vendor: u16::from_str_radix(vendor, HEX).ok()?,
        product: u16::from_str_radix(product, HEX).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HWDB: &str = "# This file has been generated using fprint-list-udev-hwdb.\n\
        usb:v9999p9999*\n\
        \n\
        # Supported by libfprint driver egismoc\n\
        usb:v1C7Ap0582*\n\
        usb:v1c7ap05a1*\n\
         ID_AUTOSUSPEND=1\n\
        \n\
        # Known unsupported devices\n\
        usb:v1C7Ap05A5*\n\
         ID_AUTOSUSPEND=1\n";

    fn id(vendor: u16, product: u16) -> UsbId {
        UsbId { vendor, product }
    }

    #[test]
    fn both_sections_are_read_in_either_hex_case_and_lines_before_them_are_neither() {
        let known = KnownReaders::parse(HWDB);
        assert_eq!(known.kind_of(id(0x1c7a, 0x0582)), ReaderKind::Supported);
        assert_eq!(known.kind_of(id(0x1c7a, 0x05a1)), ReaderKind::Supported);
        assert_eq!(known.kind_of(id(0x1c7a, 0x05a5)), ReaderKind::Unsupported);
        assert_eq!(known.kind_of(id(0x9999, 0x9999)), ReaderKind::None);
    }
}
