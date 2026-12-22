use smoothie_driver_catalog::Bus;
use smoothie_driver_catalog::Device;
use smoothie_driver_catalog::DriverCatalog;
use smoothie_driver_catalog::DriverCatalogError;
use smoothie_driver_catalog::Kind;
use smoothie_driver_catalog::LenientCatalog;
use smoothie_driver_catalog::Stock;
use smoothie_hardware_ids::AcpiHid;
use smoothie_hardware_ids::PciId;
use smoothie_hardware_ids::UsbId;

const SHIPPED: &str =
    include_str!("../../../../../smoothie/.local/share/smoothie/store/drivers.toml");

const HEAD: &str = "version = 1\nserial = 3\n";

const READER: &str = r#"
[[driver]]
id = "egis-sdcp"
kind = "fingerprint"
name = "Egis fingerprint reader"
usb = ["1c7a:05a5"]
packages = ["libfprint-egismoc-sdcp"]
replaces = ["libfprint"]
stock = "libfprint"
why = "https://example.com/reader"
from = "smoothie"
"#;

const CAMERA: &str = r#"
[[driver]]
id = "sensor"
kind = "camera"
name = "Built-in camera"
acpi = ["OVTI02E1"]
pci = ["8086:645d"]
packages = ["camera-stack"]
stock = "module"
module = "intel-ipu6"
offered_module = "intel-ipu7"
why = "https://example.com/camera"
from = "smoothie"
"#;

fn catalog(entries: &str) -> String {
    format!("{HEAD}{entries}")
}

fn strict(entries: &str) -> DriverCatalog {
    DriverCatalog::strict(&catalog(entries)).expect("the catalog in this test is valid")
}

fn refused(entries: &str) -> DriverCatalogError {
    DriverCatalog::strict(&catalog(entries))
        .expect_err("the catalog in this test is broken on purpose")
}

fn lenient(entries: &str) -> LenientCatalog {
    DriverCatalog::lenient(&catalog(entries)).expect("the top level in this test is valid")
}

#[test]
fn the_shipped_catalog_passes_its_checks() {
    let catalog = DriverCatalog::strict(SHIPPED).expect("the shipped catalog is valid");
    assert!(!catalog.drivers.is_empty());
    assert!(catalog.serial >= 1);
}

#[test]
fn an_entry_reads_into_its_fields() {
    let catalog = strict(&format!("{READER}{CAMERA}"));
    assert_eq!(catalog.serial, 3);
    let [reader, camera] = catalog.drivers.as_slice() else {
        panic!("two entries were written");
    };
    assert_eq!(reader.id, "egis-sdcp");
    assert_eq!(reader.kind, Kind::Fingerprint);
    assert_eq!(reader.stock, Stock::Libfprint);
    assert_eq!(reader.replaces, ["libfprint"]);
    assert_eq!(reader.stock_package(), Some("libfprint"));
    assert_eq!(reader.stock_from, None);
    assert_eq!(
        reader.devices,
        [Device::Usb(UsbId {
            vendor: 0x1c7a,
            product: 0x05a5
        })]
    );
    assert_eq!(camera.kind, Kind::Camera);
    assert_eq!(
        camera.stock,
        Stock::Module {
            stock: "intel-ipu6".to_owned(),
            offered: "intel-ipu7".to_owned()
        }
    );
    assert!(camera.replaces.is_empty());
    assert_eq!(camera.stock_package(), None);
    let hid: AcpiHid = "OVTI02E1".parse().expect("a valid hid");
    assert_eq!(
        camera.devices,
        [
            Device::Pci(PciId {
                vendor: 0x8086,
                device: 0x645d
            }),
            Device::Acpi(hid)
        ]
    );
    let buses: Vec<Bus> = camera.devices.iter().map(Device::bus).collect();
    assert_eq!(buses, [Bus::Pci, Bus::Acpi]);
}

#[test]
fn a_catalog_with_no_entries_is_empty() {
    assert!(strict("").drivers.is_empty());
}

#[test]
fn the_top_level_needs_a_version_and_a_serial() {
    for text in [
        "serial = 1\n",
        "version = 1\n",
        "version = 1\nserial = -1\n",
        "version = 1\nserial = \"1\"\n",
    ] {
        for error in [
            DriverCatalog::strict(text).expect_err("broken on purpose"),
            DriverCatalog::lenient(text).expect_err("broken on purpose"),
        ] {
            assert!(
                matches!(error, DriverCatalogError::TopLevel { .. }),
                "{text}: {error}"
            );
        }
    }
    let error = DriverCatalog::lenient("version = 2\nserial = 1\n").expect_err("a newer format");
    assert!(matches!(error, DriverCatalogError::WrongVersion(2)));
    let error = DriverCatalog::lenient("version = 1\nserial = [").expect_err("not TOML");
    assert!(matches!(error, DriverCatalogError::Toml(_)));
    let error =
        DriverCatalog::lenient("version = 1\nserial = 1\ndriver = 3\n").expect_err("no entries");
    assert!(matches!(error, DriverCatalogError::NotEntries));
}

#[test]
fn a_missing_field_is_named() {
    let error = refused(&READER.replace("why = \"https://example.com/reader\"\n", ""));
    assert!(matches!(
        error,
        DriverCatalogError::Missing {
            position: 0,
            field: "why"
        }
    ));
}

#[test]
fn bad_ids_are_refused() {
    for id in ["Egis", "egis_sdcp", "-egis", "egis--sdcp", "egis-", "9egis"] {
        let error = refused(&READER.replace("egis-sdcp", id));
        assert!(
            matches!(error, DriverCatalogError::Malformed { field: "id", .. }),
            "{id}: {error}"
        );
    }
}

#[test]
fn unknown_kinds_and_stock_rules_are_refused() {
    let error = refused(&READER.replace("\"fingerprint\"", "\"scanner\""));
    assert!(matches!(
        error,
        DriverCatalogError::UnknownWord { field: "kind", .. }
    ));
    let error = refused(&READER.replace("\"libfprint\"\nwhy", "\"kernel\"\nwhy"));
    assert!(matches!(
        error,
        DriverCatalogError::UnknownWord { field: "stock", .. }
    ));
}

#[test]
fn a_kind_or_stock_that_is_not_text_is_malformed() {
    let error = refused(&READER.replace("kind = \"fingerprint\"", "kind = 3"));
    assert!(matches!(
        error,
        DriverCatalogError::Malformed { field: "kind", .. }
    ));
    let error = refused(&READER.replace("stock = \"libfprint\"", "stock = true"));
    assert!(matches!(
        error,
        DriverCatalogError::Malformed { field: "stock", .. }
    ));
}

#[test]
fn a_kind_is_checked_by_its_own_stock_rule() {
    let error = refused(&READER.replace(
        "stock = \"libfprint\"",
        "stock = \"module\"\nmodule = \"egis\"\noffered_module = \"egis\"",
    ));
    assert!(matches!(
        error,
        DriverCatalogError::StockMismatch {
            kind: Kind::Fingerprint,
            stock: "module",
            wanted: "libfprint",
            ..
        }
    ));
    let error = refused(&CAMERA.replace("stock = \"module\"", "stock = \"libfprint\""));
    assert!(matches!(
        error,
        DriverCatalogError::StockMismatch {
            kind: Kind::Camera,
            ..
        }
    ));
}

#[test]
fn a_module_entry_names_its_stock_module_and_the_one_its_packages_bring() {
    for field in ["module", "offered_module"] {
        let line = CAMERA
            .lines()
            .find(|line| line.starts_with(&format!("{field} =")))
            .expect("the camera entry names both modules");
        let error = refused(&CAMERA.replace(&format!("{line}\n"), ""));
        assert!(
            matches!(error, DriverCatalogError::Missing { field: missing, .. } if missing == field),
            "{field}: {error}"
        );
        let error = refused(&CAMERA.replace(line, &format!("{field} = \"Intel IPU7\"")));
        assert!(
            matches!(error, DriverCatalogError::Malformed { field: bad, .. } if bad == field),
            "{field}: {error}"
        );
        let error =
            refused(&READER.replace("from = ", &format!("{field} = \"uvcvideo\"\nfrom = ")));
        assert!(
            matches!(error, DriverCatalogError::OnlyForModule { field: only, .. } if only == field),
            "{field}: {error}"
        );
    }
}

#[test]
fn lenient_skips_a_module_entry_that_does_not_name_the_module_its_packages_bring() {
    let read = lenient(&CAMERA.replace("offered_module = \"intel-ipu7\"\n", ""));
    assert!(read.catalog.drivers.is_empty());
    assert!(matches!(
        read.skipped[0].reason,
        DriverCatalogError::Missing {
            field: "offered_module",
            ..
        }
    ));
}

#[test]
fn stock_from_is_a_version_of_the_first_replaced_package() {
    let catalog = strict(&READER.replace("from = ", "stock_from = \"1.96.0\"\nfrom = "));
    assert_eq!(catalog.drivers[0].stock_from.as_deref(), Some("1.96.0"));
    let error = refused(&READER.replace("from = ", "stock_from = \"soon\"\nfrom = "));
    assert!(matches!(
        error,
        DriverCatalogError::Malformed {
            field: "stock_from",
            ..
        }
    ));
    let error = refused(&CAMERA.replace("from = ", "stock_from = \"2.0\"\nfrom = "));
    assert!(matches!(
        error,
        DriverCatalogError::StockFromWithoutReplaces(0)
    ));
}

#[test]
fn device_ids_must_be_written_as_sysfs_writes_them() {
    for usb in ["1C7A:05A5", "1c7a05a5", "1c7a:5a5", "1c7a:05a5x"] {
        let error = refused(&READER.replace("1c7a:05a5", usb));
        assert!(
            matches!(error, DriverCatalogError::Malformed { field: "usb", .. }),
            "{usb}: {error}"
        );
    }
    for acpi in ["ovti02e1", "OVTI02G1", "OV02E1", "OVTI002E1"] {
        let error = refused(&CAMERA.replace("OVTI02E1", acpi));
        assert!(
            matches!(error, DriverCatalogError::Malformed { field: "acpi", .. }),
            "{acpi}: {error}"
        );
    }
    let pnp = strict(&CAMERA.replace("OVTI02E1", "INT3472"));
    assert_eq!(pnp.drivers[0].devices[1].to_string(), "acpi device INT3472");
}

#[test]
fn an_entry_needs_a_device_and_a_package() {
    let error = refused(&READER.replace("usb = [\"1c7a:05a5\"]\n", ""));
    assert!(matches!(error, DriverCatalogError::NoDevice(0)));
    let error = refused(&READER.replace("[\"libfprint-egismoc-sdcp\"]", "[]"));
    assert!(matches!(
        error,
        DriverCatalogError::Malformed {
            field: "packages",
            ..
        }
    ));
}

#[test]
fn strict_refuses_unknown_keys() {
    let error = refused(&READER.replace("from = ", "form = "));
    assert!(matches!(error, DriverCatalogError::UnknownKey { .. }));
    let error = refused(&format!("notes = \"later\"\n{READER}"));
    assert!(matches!(error, DriverCatalogError::Stray(_)));
}

#[test]
fn why_must_be_an_https_address() {
    let error = refused(&READER.replace("https://example.com/reader", "http://example.com"));
    assert!(matches!(
        error,
        DriverCatalogError::Malformed { field: "why", .. }
    ));
}

#[test]
fn an_id_is_used_once() {
    let error = refused(&format!(
        "{READER}{}",
        CAMERA.replace("\"sensor\"", "\"egis-sdcp\"")
    ));
    assert!(matches!(error, DriverCatalogError::SameId(id) if id == "egis-sdcp"));
}

#[test]
fn a_device_belongs_to_one_entry() {
    let second = CAMERA.replace("acpi = [\"OVTI02E1\"]", "usb = [\"1c7a:05a5\"]");
    let error = refused(&format!("{READER}{second}"));
    let DriverCatalogError::SameDevice { first, second, .. } = error else {
        panic!("a device in two entries is refused as SameDevice");
    };
    assert_eq!((first.as_str(), second.as_str()), ("egis-sdcp", "sensor"));
    let error = refused(&READER.replace("[\"1c7a:05a5\"]", "[\"1c7a:05a5\", \"1c7a:05a5\"]"));
    assert!(matches!(error, DriverCatalogError::SameDevice { .. }));
}

#[test]
fn lenient_ignores_unknown_keys() {
    let read = lenient(&format!(
        "notes = \"later\"\n{}",
        READER.replace("from = ", "colour = \"red\"\nfrom = ")
    ));
    assert!(read.skipped.is_empty());
    assert_eq!(read.catalog.drivers.len(), 1);
}

#[test]
fn lenient_skips_entries_it_cannot_use_and_keeps_the_rest() {
    let scanner = CAMERA
        .replace("\"sensor\"", "\"scanner\"")
        .replace("\"camera\"", "\"scanner\"")
        .replace("8086:645d", "8086:0001")
        .replace("OVTI02E1", "INT0001");
    let kernel = CAMERA
        .replace("\"sensor\"", "\"other\"")
        .replace("\"module\"", "\"firmware\"")
        .replace("8086:645d", "8086:0002")
        .replace("OVTI02E1", "INT0002");
    let again = CAMERA.replace("\"sensor\"", "\"again\"");
    let read = lenient(&format!("{scanner}{kernel}{CAMERA}{again}{READER}"));
    let kept: Vec<&str> = read
        .catalog
        .drivers
        .iter()
        .map(|driver| driver.id.as_str())
        .collect();
    assert_eq!(kept, ["sensor", "egis-sdcp"]);
    let skipped: Vec<(usize, Option<&str>)> = read
        .skipped
        .iter()
        .map(|skipped| (skipped.position, skipped.id.as_deref()))
        .collect();
    assert_eq!(
        skipped,
        [(0, Some("scanner")), (1, Some("other")), (3, Some("again"))]
    );
    assert!(matches!(
        read.skipped[0].reason,
        DriverCatalogError::UnknownWord { field: "kind", .. }
    ));
    assert!(matches!(
        read.skipped[2].reason,
        DriverCatalogError::SameDevice { .. }
    ));
    assert!(read.skipped[0].to_string().contains("scanner"));
}
