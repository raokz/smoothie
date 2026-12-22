use crate::firmware::fields::Fields;
use crate::firmware::flags::DeviceFlags;
use crate::firmware::flags::Problems;

const REVOCATION_LIST_PLUGIN: &str = "uefi_dbx";
const SIGNATURE_DATABASE_PLUGIN: &str = "uefi_db";
const OWNER_KEY_PLUGINS: [&str; 2] = ["uefi_kek", "uefi_pk"];
const SYSTEM_FIRMWARE_PLUGIN: &str = "uefi_capsule";
const SYSTEM_FIRMWARE_ICON: &str = "computer";
const EMBEDDED_CONTROLLER_NAME: &str = "embedded controller";
const SSD_PLUGIN: &str = "nvme";
const DRIVE_PLUGINS: [&str; 2] = ["ata", "scsi"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    SystemFirmware,
    EmbeddedController,
    RevocationList,
    SignatureDatabase,
    OwnerKey,
    Ssd,
    Drive,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Restart {
    None,
    ToFinish,
    Shutdown,
}

impl Restart {
    #[must_use]
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Restart::None => "none",
            Restart::ToFinish => "to_finish",
            Restart::Shutdown => "shutdown",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Device {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) vendor: Option<String>,
    pub(super) version: String,
    pub(super) plugin: String,
    pub(super) icons: Vec<String>,
    pub(super) flags: DeviceFlags,
    pub(super) problems: Problems,
}

impl Device {
    #[must_use]
    pub(super) fn from_fields(fields: &Fields) -> Option<Device> {
        let id = fields.text("DeviceId").filter(|id| !id.is_empty())?;
        Some(Device {
            id: id.to_string(),
            name: fields.owned_text("Name"),
            vendor: fields.text("Vendor").map(String::from),
            version: fields.owned_text("Version"),
            plugin: fields.owned_text("Plugin"),
            icons: fields.texts("Icon"),
            flags: DeviceFlags::from_bits(fields.number("Flags").unwrap_or_default()),
            problems: Problems::from_bits(fields.number("Problems").unwrap_or_default()),
        })
    }

    #[must_use]
    pub(super) fn is_updatable(&self) -> bool {
        self.flags.contains(DeviceFlags::UPDATABLE)
            || self.flags.contains(DeviceFlags::UPDATABLE_HIDDEN)
    }

    #[must_use]
    pub(super) fn kind(&self) -> Kind {
        let plugin = self.plugin.as_str();
        if plugin == REVOCATION_LIST_PLUGIN {
            Kind::RevocationList
        } else if plugin == SIGNATURE_DATABASE_PLUGIN {
            Kind::SignatureDatabase
        } else if OWNER_KEY_PLUGINS.contains(&plugin) {
            Kind::OwnerKey
        } else if self.is_system_firmware() {
            Kind::SystemFirmware
        } else if self.name.to_lowercase().contains(EMBEDDED_CONTROLLER_NAME) {
            Kind::EmbeddedController
        } else if plugin == SSD_PLUGIN {
            Kind::Ssd
        } else if DRIVE_PLUGINS.contains(&plugin) {
            Kind::Drive
        } else {
            Kind::Other
        }
    }

    #[must_use]
    fn installs_as_a_capsule(&self) -> bool {
        self.plugin == SYSTEM_FIRMWARE_PLUGIN
    }

    fn is_system_firmware(&self) -> bool {
        self.installs_as_a_capsule() && self.icons.iter().any(|icon| icon == SYSTEM_FIRMWARE_ICON)
    }

    #[must_use]
    pub(super) fn restart(&self) -> Restart {
        if self.flags.contains(DeviceFlags::NEEDS_SHUTDOWN) {
            Restart::Shutdown
        } else if self.flags.contains(DeviceFlags::NEEDS_REBOOT) {
            Restart::ToFinish
        } else {
            Restart::None
        }
    }

    #[must_use]
    pub(super) fn finishes_while_starting(&self) -> bool {
        self.restart() != Restart::None
    }

    #[must_use]
    pub(super) fn has_lvfs_metadata(&self) -> bool {
        self.flags.contains(DeviceFlags::SUPPORTED)
    }

    #[must_use]
    pub(super) fn unavailable(&self) -> Option<&'static str> {
        self.problems.first_line()
    }

    #[must_use]
    pub(super) fn is_out_of_reach(&self) -> bool {
        self.problems.out_of_reach()
    }

    #[must_use]
    pub(super) fn can_be_offered(&self) -> bool {
        if self.problems.has_a_better_device() {
            return false;
        }
        self.flags.contains(DeviceFlags::UPDATABLE) || self.unavailable().is_some()
    }
}
