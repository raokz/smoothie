use crate::firmware::device::Device;
use crate::firmware::device::Kind;

const SYSTEM_FIRMWARE: &str = "System firmware";
const EMBEDDED_CONTROLLER: &str = "Embedded controller";
const REVOCATION_LIST: &str = "Secure Boot revocation list";
const MARKS: [char; 3] = ['™', '®', '©'];
const UNKNOWN_VENDOR: &str = "Unknown";

#[must_use]
pub(super) fn plain_name(device: &Device) -> String {
    let name = without_marks(&device.name);
    match device.kind() {
        Kind::SystemFirmware => SYSTEM_FIRMWARE.to_string(),
        Kind::EmbeddedController => EMBEDDED_CONTROLLER.to_string(),
        Kind::RevocationList => REVOCATION_LIST.to_string(),
        Kind::SignatureDatabase | Kind::OwnerKey => {
            format!("Secure Boot key ({})", with_maker(device, &name))
        }
        Kind::Ssd => format!("SSD ({})", with_maker(device, &name)),
        Kind::Drive => format!("Drive ({})", with_maker(device, &name)),
        Kind::Other => name,
    }
}

fn without_marks(name: &str) -> String {
    let unmarked: String = name
        .chars()
        .filter(|letter| !MARKS.contains(letter))
        .collect();
    unmarked.trim().to_string()
}

fn with_maker(device: &Device, name: &str) -> String {
    let Some(maker) = device
        .vendor
        .as_deref()
        .map(without_marks)
        .filter(|maker| !maker.is_empty() && maker != UNKNOWN_VENDOR)
    else {
        return name.to_string();
    };
    if name.to_lowercase().starts_with(&maker.to_lowercase()) {
        return name.to_string();
    }
    format!("{maker} {name}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firmware::flags::DeviceFlags;
    use crate::firmware::flags::Problems;

    fn device(name: &str, vendor: Option<&str>, plugin: &str) -> Device {
        Device {
            id: "1".to_string(),
            name: name.to_string(),
            vendor: vendor.map(String::from),
            version: "1.0".to_string(),
            plugin: plugin.to_string(),
            icons: Vec::new(),
            flags: DeviceFlags::default(),
            problems: Problems::default(),
        }
    }

    #[test]
    fn the_system_firmware_is_told_by_its_computer_icon_not_its_name() {
        let firmware = Device {
            icons: vec!["computer".to_string()],
            ..device("ThinkPad P14s BIOS", Some("LENOVO"), "uefi_capsule")
        };
        assert_eq!(plain_name(&firmware), "System firmware");
        let other_capsule = device("UEFI Device Firmware", Some("LENOVO"), "uefi_capsule");
        assert_eq!(plain_name(&other_capsule), "UEFI Device Firmware");
    }

    #[test]
    fn the_embedded_controller_is_named_in_plain_words() {
        let controller = device("Embedded Controller", None, "uefi_capsule");
        assert_eq!(plain_name(&controller), "Embedded controller");
    }

    #[test]
    fn the_revocation_list_is_named_for_secure_boot() {
        assert_eq!(
            plain_name(&device("UEFI dbx", Some("Microsoft"), "uefi_dbx")),
            "Secure Boot revocation list"
        );
    }

    #[test]
    fn a_drive_names_its_maker_once() {
        let ssd = device("Samsung SSD 980", Some("Samsung"), "nvme");
        assert_eq!(plain_name(&ssd), "SSD (Samsung SSD 980)");
        let disk = device("HARDDISK", Some("QEMU"), "scsi");
        assert_eq!(plain_name(&disk), "Drive (QEMU HARDDISK)");
    }

    #[test]
    fn an_unknown_maker_is_left_out() {
        let key = device("Platform Key", Some("Unknown"), "uefi_pk");
        assert_eq!(plain_name(&key), "Secure Boot key (Platform Key)");
    }

    #[test]
    fn other_devices_keep_their_name_without_trademark_signs() {
        let camera = device("Integrated Webcam™", Some("ACME Corp."), "test");
        assert_eq!(plain_name(&camera), "Integrated Webcam");
    }
}
