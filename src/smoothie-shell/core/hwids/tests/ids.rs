use smoothie_hardware_ids::AcpiHid;
use smoothie_hardware_ids::NotAPciId;
use smoothie_hardware_ids::NotAUsbId;
use smoothie_hardware_ids::NotAnAcpiHid;
use smoothie_hardware_ids::PciId;
use smoothie_hardware_ids::UsbId;

const ARC: PciId = PciId {
    vendor: 0x8086,
    device: 0x64a0,
};

#[test]
fn a_usb_id_is_two_four_digit_hex_halves_in_either_case() {
    let parsed: Result<UsbId, NotAUsbId> = "1C7A:05a5".parse();
    assert_eq!(
        parsed,
        Ok(UsbId {
            vendor: 0x1c7a,
            product: 0x05a5
        })
    );
    assert_eq!(parsed.unwrap().to_string(), "1c7a:05a5");
    for bad in [
        "1c7a05a5",
        "1c7a:5a5",
        "1c7a:05a5:1",
        "zz7a:05a5",
        "+c7a:05a5",
        "",
    ] {
        assert_eq!(bad.parse::<UsbId>(), Err(NotAUsbId), "{bad}");
    }
}

#[test]
fn a_pci_id_parses_and_prints_as_vendor_and_device_in_four_hex_digits() {
    let broadcom = PciId {
        vendor: 0x14e4,
        device: 0x43a0,
    };
    assert_eq!(broadcom.to_string(), "14e4:43a0");
    assert_eq!("14E4:43a0".parse(), Ok(broadcom));
    assert_eq!("14e4-43a0".parse::<PciId>(), Err(NotAPciId));
}

#[test]
fn a_pci_name_is_found_under_its_vendor_only() {
    let names = "1002  AMD\n\t64a0  Not this one\n8086  Intel Corporation\n# a note\n\t643e  Some NPU\n\t64a0  Arc Graphics 130V/140V GPU\n\t\t1234 5678  Subsystem\n";
    assert_eq!(
        ARC.name_in(names).as_deref(),
        Some("Arc Graphics 130V/140V GPU")
    );
    let unknown = PciId {
        device: 0xffff,
        ..ARC
    };
    assert_eq!(unknown.name_in(names), None);
}

#[test]
fn an_acpi_hid_is_pnp_or_acpi_style_and_reads_in_upper_case() {
    let pnp: AcpiHid = "int3472".parse().expect("a PNP style hid");
    assert_eq!(pnp.as_str(), "INT3472");
    let acpi: AcpiHid = "OVTI02E1".parse().expect("an ACPI style hid");
    assert_eq!(acpi.to_string(), "OVTI02E1");
    for bad in ["OVTI02G1", "OV02E1", "OVTI002E1", "IN3472", ""] {
        assert_eq!(bad.parse::<AcpiHid>(), Err(NotAnAcpiHid), "{bad}");
    }
}
