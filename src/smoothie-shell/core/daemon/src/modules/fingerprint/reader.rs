use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::util::fingerprint_readers::{KnownReaders, ReaderKind};
use crate::util::sysfs;
use crate::util::uevent::Uevent;
use crate::util::usb::{self, UsbId};

const MAKER_FILE: &str = "manufacturer";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Listing {
    pub(super) kind: ReaderKind,
    pub(super) usb: Option<UsbId>,
}

impl Listing {
    #[must_use]
    pub(super) fn listed(self) -> bool {
        self.kind != ReaderKind::None
    }

    #[must_use]
    pub(super) fn confirmed(self, by: Option<Confirming>) -> Listing {
        match by {
            Some(Confirming { usb, serves: true }) => Listing {
                kind: ReaderKind::Supported,
                usb: Some(usb),
            },
            Some(Confirming { serves: false, .. }) | None => self,
        }
    }

    #[must_use]
    pub(super) fn to_json(self) -> Value {
        json!({
            "reader": self.kind.as_str(),
            "usb": self.usb.map(|usb| usb.to_string()),
            "listed": self.listed(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Confirming {
    pub(super) usb: UsbId,
    pub(super) serves: bool,
}

impl Confirming {
    #[must_use]
    pub(super) fn asked(usb: UsbId) -> Confirming {
        Confirming { usb, serves: false }
    }
}

pub(super) struct Scan {
    pub(super) listing: Listing,
    pub(super) unconfirmed: Option<UsbId>,
    pub(super) known: Arc<KnownReaders>,
}

#[must_use]
pub(super) fn scan(root: &Path, kept: Option<Arc<KnownReaders>>) -> Scan {
    let known = KnownReaders::read(root, kept);
    let plugged = usb::plugged_in(root);
    let listing = [ReaderKind::Supported, ReaderKind::Unsupported]
        .into_iter()
        .find_map(|wanted| {
            let found = plugged
                .iter()
                .find(|plugged| known.kind_of(plugged.usb) == wanted)?;
            Some(Listing {
                kind: wanted,
                usb: Some(found.usb),
            })
        })
        .unwrap_or_default();
    let unconfirmed = match listing.kind {
        ReaderKind::Unsupported => listing.usb,
        ReaderKind::Supported | ReaderKind::None => None,
    };
    Scan {
        listing,
        unconfirmed,
        known,
    }
}

#[must_use]
pub(super) fn maker(root: &Path, usb: UsbId) -> Option<String> {
    let plugged = usb::plugged_in(root)
        .into_iter()
        .find(|plugged| plugged.usb == usb)?;
    sysfs::text(&plugged.folder.join(MAKER_FILE)).filter(|maker| !maker.is_empty())
}

#[must_use]
pub(super) fn is_usb_device_change(uevent: &Uevent) -> bool {
    uevent.field("SUBSYSTEM") == Some("usb")
        && uevent.field("DEVTYPE") == Some("usb_device")
        && matches!(uevent.field("ACTION"), Some("add" | "remove"))
}

#[cfg(test)]
mod tests;
