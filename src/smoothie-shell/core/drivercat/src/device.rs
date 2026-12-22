use std::fmt;

use smoothie_hardware_ids::AcpiHid;
use smoothie_hardware_ids::PciId;
use smoothie_hardware_ids::UsbId;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Bus {
    Usb,
    Pci,
    Acpi,
}

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Device {
    Usb(UsbId),
    Pci(PciId),
    Acpi(AcpiHid),
}

impl Bus {
    pub const ALL: [Bus; 3] = [Bus::Usb, Bus::Pci, Bus::Acpi];

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Bus::Usb => "usb",
            Bus::Pci => "pci",
            Bus::Acpi => "acpi",
        }
    }
}

impl Device {
    #[must_use]
    pub fn bus(&self) -> Bus {
        match self {
            Device::Usb(_) => Bus::Usb,
            Device::Pci(_) => Bus::Pci,
            Device::Acpi(_) => Bus::Acpi,
        }
    }

    pub(crate) fn written_as_catalog_writes(bus: Bus, text: &str) -> Option<Device> {
        let device = match bus {
            Bus::Usb => Device::Usb(text.parse().ok()?),
            Bus::Pci => Device::Pci(text.parse().ok()?),
            Bus::Acpi => Device::Acpi(text.parse().ok()?),
        };
        (device.id_text() == text).then_some(device)
    }

    fn id_text(&self) -> String {
        match self {
            Device::Usb(usb) => usb.to_string(),
            Device::Pci(pci) => pci.to_string(),
            Device::Acpi(hid) => hid.to_string(),
        }
    }
}

impl fmt::Display for Bus {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.key())
    }
}

impl fmt::Display for Device {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} device {}", self.bus(), self.id_text())
    }
}
