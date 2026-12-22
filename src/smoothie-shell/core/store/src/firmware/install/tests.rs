use std::collections::HashMap;
use std::fs;
use std::fs::File;
use std::io::Read;
use std::time::Duration;
use std::time::SystemTime;

use rustix::fs::SealFlags;
use serde_json::Value as Json;
use serde_json::json;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value;

use super::download;
use super::download::ReleaseFile;
use super::target::InstallRefused;
use super::target::InstallTarget;
use super::target::MOST_BYTES;
use crate::firmware::device::Device;
use crate::firmware::fields::Fields;
use crate::firmware::flags::HeldBack;
use crate::firmware::machine::Machine;
use crate::firmware::release::Release;
use crate::firmware::shown::Firmware;
use crate::firmware::shown::FirmwareUpdate;
use crate::firmware::shown::FwupdState;
use crate::firmware::skipped::Failures;

const DOCK: &str = "a45df35ac0e948ee180fe216a5f703f32dda163f";
const SHA256: &str = "28d1bac4f5c22dad99de40efd065188bb2dfc7e29af5c7f2714362181375eacc";
const HELLO_SHA256: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
const LOCATION: &str = "https://fwupd.org/downloads/dock-2.0.cab";
const UPDATABLE: u64 = 1 << 1;
const REQUIRE_AC_POWER: u64 = 1 << 4;
const IN_USE: u64 = 1 << 10;

fn fields(pairs: Vec<(&str, Value<'static>)>) -> Fields {
    let map: HashMap<String, OwnedValue> = pairs
        .into_iter()
        .map(|(key, value)| (key.to_string(), OwnedValue::try_from(value).unwrap()))
        .collect();
    Fields::from(map)
}

fn texts(listed: &[&str]) -> Value<'static> {
    Value::from(
        listed
            .iter()
            .map(|text| (*text).to_string())
            .collect::<Vec<String>>(),
    )
}

fn dock(plugin: &str, problems: u64) -> Device {
    Device::from_fields(&fields(vec![
        ("DeviceId", Value::from(DOCK)),
        ("Name", Value::from("USB-C Dock")),
        ("Plugin", Value::from(plugin.to_string())),
        ("Flags", Value::from(UPDATABLE)),
        ("Problems", Value::from(problems)),
        ("Version", Value::from("1.0")),
    ]))
    .unwrap()
}

fn release(size: u64, locations: &[&str]) -> Release {
    Release::from_fields(&fields(vec![
        ("Version", Value::from("2.0")),
        ("Size", Value::from(size)),
        ("Checksum", Value::from(SHA256)),
        ("Locations", texts(locations)),
        ("RemoteId", Value::from("lvfs")),
        ("Filename", Value::from("dock-2.0.cab")),
    ]))
    .unwrap()
}

fn offering(device: Device, release: Release, failures: &str) -> Firmware {
    let state = FwupdState {
        devices: vec![device.clone()],
        updates: vec![FirmwareUpdate { device, release }],
        checked: Some(SystemTime::now()),
        last_result: None,
    };
    Firmware::shown(&state, Machine::default(), &Failures::parse(failures))
}

fn dock_offered() -> Firmware {
    offering(dock("dell_dock", 0), release(10, &[LOCATION]), "")
}

fn asked(firmware: &Firmware, args: &Json) -> Result<InstallTarget, InstallRefused> {
    InstallTarget::asked(args, Some(firmware))
}

fn refused_code(firmware: &Firmware, args: &Json) -> &'static str {
    asked(firmware, args).unwrap_err().code
}

fn dock_target() -> InstallTarget {
    asked(&dock_offered(), &json!({"device": DOCK, "version": "2.0"})).unwrap()
}

#[test]
fn a_firmware_job_takes_the_release_fwupd_offered_never_what_the_request_names() {
    let target = asked(
        &dock_offered(),
        &json!({
            "kind": "firmware",
            "device": DOCK,
            "version": "2.0",
            "locations": ["https://example.com/other.cab"],
            "url": "https://example.com/other.cab",
            "sha256": HELLO_SHA256,
            "filename": "other.cab",
        }),
    )
    .unwrap();
    assert_eq!(target.device_id, DOCK);
    assert_eq!(target.locations, [LOCATION]);
    assert_eq!(target.sha256, SHA256);
    assert_eq!(target.file_name, "dock-2.0.cab");
    assert_eq!(target.size, 10);
}

#[test]
fn a_version_other_than_the_one_offered_is_refused_as_stale() {
    let firmware = dock_offered();
    assert_eq!(
        refused_code(&firmware, &json!({"device": DOCK, "version": "1.9"})),
        "stale"
    );
}

#[test]
fn an_unknown_device_or_a_missing_version_is_refused() {
    let firmware = dock_offered();
    assert_eq!(
        refused_code(&firmware, &json!({"device": "other", "version": "2.0"})),
        "not_found"
    );
    assert_eq!(
        refused_code(&firmware, &json!({"device": DOCK})),
        "bad_request"
    );
    let nothing_read = InstallTarget::asked(&json!({"device": DOCK, "version": "2.0"}), None);
    assert_eq!(nothing_read.unwrap_err().code, "not_found");
}

#[test]
fn a_skipped_release_installs_only_through_install_anyway() {
    let firmware = offering(
        dock("dell_dock", 0),
        release(10, &[LOCATION]),
        &format!("{DOCK}\t2.0\t2\n"),
    );
    assert_eq!(
        refused_code(&firmware, &json!({"device": DOCK, "version": "2.0"})),
        "skipped"
    );
    let anyway = asked(
        &firmware,
        &json!({"device": DOCK, "version": "2.0", "anyway": true}),
    );
    assert!(anyway.is_ok());
}

#[test]
fn a_device_fwupd_holds_back_is_refused_with_its_line() {
    let args = json!({"device": DOCK, "version": "2.0"});
    let no_charger = offering(
        dock("dell_dock", REQUIRE_AC_POWER),
        release(10, &[LOCATION]),
        "",
    );
    let refused = asked(&no_charger, &args).unwrap_err();
    assert_eq!(refused.code, "power");
    assert_eq!(refused.msg, HeldBack::NoCharger.line());
    let in_use = offering(dock("dell_dock", IN_USE), release(10, &[LOCATION]), "");
    assert_eq!(refused_code(&in_use, &args), "blocked");
}

#[test]
fn a_release_without_a_size_a_secure_address_or_too_large_is_refused() {
    let args = json!({"device": DOCK, "version": "2.0"});
    for firmware in [
        offering(dock("dell_dock", 0), release(0, &[LOCATION]), ""),
        offering(
            dock("dell_dock", 0),
            release(MOST_BYTES + 1, &[LOCATION]),
            "",
        ),
        offering(
            dock("dell_dock", 0),
            release(10, &["http://fwupd.org/downloads/dock-2.0.cab"]),
            "",
        ),
    ] {
        assert_eq!(refused_code(&firmware, &args), "blocked");
    }
}

#[test]
fn a_download_is_installed_only_when_its_sha256_matches() {
    let release = ReleaseFile::made().unwrap();
    fs::write(release.path_for_curl(), "hello").unwrap();
    let mut release = release.sealed().unwrap();
    assert!(release.matches_checksum(HELLO_SHA256).unwrap());
    assert!(
        release
            .matches_checksum(&HELLO_SHA256.to_uppercase())
            .unwrap()
    );
    assert!(!release.matches_checksum(SHA256).unwrap());
}

#[test]
fn the_download_lives_only_in_memory_and_reaches_fwupd_sealed() {
    let release = ReleaseFile::made().unwrap();
    let path = release.path_for_curl();
    fs::write(&path, "partial").unwrap();
    assert!(fs::remove_file(&path).is_err());
    fs::write(&path, "hello").unwrap();
    let sealed = release.sealed().unwrap();
    let seals = rustix::fs::fcntl_get_seals(sealed.as_file()).unwrap();
    assert!(
        seals.contains(SealFlags::WRITE | SealFlags::SHRINK | SealFlags::GROW | SealFlags::SEAL)
    );
    let mut read_back = String::new();
    File::open(&path)
        .unwrap()
        .read_to_string(&mut read_back)
        .unwrap();
    assert_eq!(read_back, "hello");
    assert!(fs::write(&path, "other").is_err());
}

#[test]
fn a_release_is_still_offered_only_with_the_same_version_and_checksum() {
    let target = dock_target();
    assert!(target.is_offered_as(&release(10, &[LOCATION])));
    let newer = Release {
        version: "2.1".to_string(),
        ..release(10, &[LOCATION])
    };
    assert!(!target.is_offered_as(&newer));
    let rebuilt = Release {
        sha256: Some(HELLO_SHA256.to_string()),
        ..release(10, &[LOCATION])
    };
    assert!(!target.is_offered_as(&rebuilt));
}

#[test]
fn a_download_may_run_a_mebibyte_past_the_stated_size_but_never_past_the_limit() {
    let args = json!({"device": DOCK, "version": "2.0"});
    assert_eq!(dock_target().most_bytes(), 10 + 1024 * 1024);
    let largest = offering(dock("dell_dock", 0), release(MOST_BYTES, &[LOCATION]), "");
    assert_eq!(asked(&largest, &args).unwrap().most_bytes(), MOST_BYTES);
}

#[test]
fn the_time_cap_allows_two_minutes_plus_a_second_per_128_kib() {
    assert_eq!(download::time_cap(0), Duration::from_mins(2));
    assert_eq!(
        download::time_cap(128 * 1024 + 1),
        Duration::from_mins(2) + Duration::from_secs(2)
    );
    assert_eq!(
        download::time_cap(MOST_BYTES),
        Duration::from_mins(2) + Duration::from_secs(2048)
    );
}

mod ending;
mod readiness;
