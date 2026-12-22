use std::env;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process;

use smoothie_driver_catalog::Copies;
use smoothie_driver_catalog::newest_valid;

const SHIPPED_ENTRY: &str = r#"
[[driver]]
id = "shipped"
kind = "fingerprint"
name = "Reader"
usb = ["1c7a:05a5"]
packages = ["reader"]
stock = "libfprint"
why = "https://example.com/reader"
from = "smoothie"
"#;

fn folder(test: &str) -> PathBuf {
    let folder = env::temp_dir().join(format!("smoothie-drivercat-{}-{test}", process::id()));
    fs::remove_dir_all(&folder).ok();
    fs::create_dir_all(&folder).expect("the catalog folder is made");
    folder
}

fn written(folder: &Path, name: &str, serial: u64, id: &str) -> PathBuf {
    let file = folder.join(name);
    let entry = SHIPPED_ENTRY.replace("\"shipped\"", &format!("\"{id}\""));
    fs::write(&file, format!("version = 1\nserial = {serial}\n{entry}"))
        .expect("the catalog copy is written");
    file
}

fn chosen(copies: Copies<'_>) -> Option<String> {
    newest_valid(copies).map(|read| read.catalog.drivers[0].id.clone())
}

#[test]
fn the_highest_serial_wins_whatever_the_file_times() {
    let folder = folder("serial");
    let shipped = written(&folder, "shipped.toml", 5, "shipped");
    let fetched = written(&folder, "fetched.toml", 4, "fetched");
    let copies = Copies {
        fetched: Some(&fetched),
        shipped: &shipped,
    };
    assert_eq!(chosen(copies).as_deref(), Some("shipped"));
    written(&folder, "fetched.toml", 6, "fetched");
    assert_eq!(chosen(copies).as_deref(), Some("fetched"));
    fs::remove_dir_all(&folder).ok();
}

#[test]
fn a_tie_goes_to_the_fetched_copy() {
    let folder = folder("tie");
    let shipped = written(&folder, "shipped.toml", 2, "shipped");
    let fetched = written(&folder, "fetched.toml", 2, "fetched");
    let copies = Copies {
        fetched: Some(&fetched),
        shipped: &shipped,
    };
    assert_eq!(chosen(copies).as_deref(), Some("fetched"));
    fs::remove_dir_all(&folder).ok();
}

#[test]
fn a_broken_or_missing_copy_is_passed_over() {
    let folder = folder("broken");
    let shipped = written(&folder, "shipped.toml", 1, "shipped");
    let fetched = folder.join("fetched.toml");
    let copies = Copies {
        fetched: Some(&fetched),
        shipped: &shipped,
    };
    assert_eq!(chosen(copies).as_deref(), Some("shipped"));
    fs::write(&fetched, "version = 1\nserial = 9\n[[driver").unwrap();
    assert_eq!(chosen(copies).as_deref(), Some("shipped"));
    let no_fetched = Copies {
        fetched: None,
        shipped: &shipped,
    };
    assert_eq!(chosen(no_fetched).as_deref(), Some("shipped"));
    fs::remove_dir_all(&folder).ok();
}
