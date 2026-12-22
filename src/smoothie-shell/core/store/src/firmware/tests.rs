use std::collections::HashMap;
use std::pin::pin;
use std::time::Duration;
use std::time::UNIX_EPOCH;

use futures_util::Stream;
use futures_util::StreamExt;
use futures_util::stream;
use serde_json::Value as Json;
use serde_json::json;
use tokio::time;
use tokio::time::Instant;
use zbus::Message;
use zbus::names::OwnedErrorName;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value;

use super::bus;
use super::device::Device;
use super::device::Restart;
use super::fields::Fields;
use super::history;
use super::machine::Machine;
use super::refresh;
use super::refresh::RefreshRun;
use super::release::Release;
use super::release::Urgency;
use super::remotes;
use super::shown::Firmware;
use super::shown::FirmwareUpdate;
use super::shown::FwupdState;
use super::skipped::Failures;
use super::waiting::FirmwareWaiting;
use super::waiting::UrgentRelease;
use super::watch;

const CAMERA_ID: &str = "08d460be0f1f9f128413f816022a6439e0078018";
const CAMERA_SHA256: &str = "28d1bac4f5c22dad99de40efd065188bb2dfc7e29af5c7f2714362181375eacc";
const UPDATABLE_SUPPORTED: u64 = 4_785_074_704_744_482;
const DBX_FLAGS: u64 = 4_653_133_745_619_235;
const KEK_FLAGS: u64 = 4_644_475_091_550_465;
const KEK_CA_FLAGS: u64 = 4_644_337_652_596_995;
const DB_CA_FLAGS: u64 = 4_644_337_115_726_115;
const CAMERA_HISTORY_FLAGS: u64 = 4_785_074_708_938_786;
const NEEDS_REBOOT: u64 = 1 << 8;
const UPDATABLE_HIDDEN: u64 = 1 << 37;
const NEEDS_SHUTDOWN: u64 = 1 << 17;
const ALLOW_GENERIC_MESSAGE: u64 = 1;
const REPLUG: &str = "Unplug the webcam and plug it in again.";
const REQUIRE_AC_POWER: u64 = 1 << 4;
const UPDATE_PENDING: u64 = 1 << 3;
const FIRMWARE_LOCKED: u64 = 1 << 14;
const SUPPORTED: u64 = 1 << 5;
const LVFS_CHECKED: u64 = 1_797_699_579;
const NEVER_DOWNLOADED: u64 = u64::MAX;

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

fn camera_fields(update_message: Option<&str>) -> Fields {
    let mut pairs = vec![
        ("DeviceId", Value::from(CAMERA_ID)),
        ("Name", Value::from("Integrated Webcam™")),
        ("Vendor", Value::from("ACME Corp.")),
        ("VendorId", Value::from("USB:0x046D")),
        ("Flags", Value::from(UPDATABLE_SUPPORTED)),
        ("RequestFlags", Value::from(ALLOW_GENERIC_MESSAGE)),
        ("Summary", Value::from("Fake webcam")),
        ("Plugin", Value::from("test")),
        ("Version", Value::from("1.2.2")),
        ("VersionFormat", Value::from(4_u32)),
    ];
    if let Some(message) = update_message {
        pairs.push(("UpdateMessage", Value::from(message.to_string())));
    }
    fields(pairs)
}

fn camera() -> Device {
    Device::from_fields(&camera_fields(None)).unwrap()
}

fn device(id: &str, name: &str, plugin: &str, flags: u64) -> Device {
    Device::from_fields(&fields(vec![
        ("DeviceId", Value::from(id.to_string())),
        ("Name", Value::from(name.to_string())),
        ("Vendor", Value::from("Microsoft")),
        ("Plugin", Value::from(plugin.to_string())),
        ("Flags", Value::from(flags)),
        ("Version", Value::from("2023")),
    ]))
    .unwrap()
}

fn system_firmware(flags: u64, problems: u64) -> Device {
    Device::from_fields(&fields(vec![
        ("DeviceId", Value::from("firmware")),
        ("Name", Value::from("ThinkPad P14s BIOS")),
        ("Plugin", Value::from("uefi_capsule")),
        ("Icon", texts(&["computer"])),
        ("Flags", Value::from(flags)),
        ("Problems", Value::from(problems)),
        ("Version", Value::from("1.0")),
    ]))
    .unwrap()
}

fn release_fields(urgency: u32, issues: &[&str]) -> Fields {
    let mut pairs = vec![
        ("RemoteId", Value::from("lvfs")),
        ("AppstreamId", Value::from("org.fwupd.fakedevice.firmware")),
        ("Filename", Value::from("fakedevice124.cab")),
        ("Name", Value::from("FakeDevice")),
        ("Size", Value::from(10_u64)),
        (
            "Summary",
            Value::from("Firmware for the ACME Corp Integrated Webcam"),
        ),
        (
            "Description",
            Value::from(
                "<p>Fixes another bug with the flux capacitor to prevent time going backwards.</p>",
            ),
        ),
        (
            "Checksum",
            Value::from(format!(
                "20e11e8626d3d63f1e8636d673d805eced3a2d46,{CAMERA_SHA256}"
            )),
        ),
        (
            "Locations",
            texts(&[
                format!("https://fwupd.org/downloads/{CAMERA_SHA256}-fakedevice124.cab").as_str(),
            ]),
        ),
        ("Version", Value::from("1.2.4")),
        ("Vendor", Value::from("LVFS")),
        ("TrustFlags", Value::from(6_u64)),
        ("Urgency", Value::from(urgency)),
    ];
    if !issues.is_empty() {
        pairs.push(("Issues", texts(issues)));
    }
    fields(pairs)
}

fn release() -> Release {
    Release::from_fields(&release_fields(2, &[])).unwrap()
}

fn update(device: Device) -> FirmwareUpdate {
    FirmwareUpdate {
        device,
        release: release(),
    }
}

fn state(updates: Vec<FirmwareUpdate>) -> FwupdState {
    FwupdState {
        devices: updates.iter().map(|update| update.device.clone()).collect(),
        updates,
        checked: UNIX_EPOCH.checked_add(Duration::from_secs(LVFS_CHECKED)),
        last_result: None,
    }
}

fn shown(state: &FwupdState) -> Firmware {
    Firmware::shown(state, Machine::default(), &Failures::default())
}

fn remote(id: &str, enabled: bool, modified: u64) -> Fields {
    fields(vec![
        ("RemoteId", Value::from(id.to_string())),
        ("Enabled", Value::from(enabled)),
        ("ModificationTime", Value::from(modified)),
    ])
}

#[test]
fn a_device_reads_from_fwupds_fields() {
    let camera = camera();
    assert_eq!(camera.id, CAMERA_ID);
    assert_eq!(camera.version, "1.2.2");
    assert_eq!(camera.plugin, "test");
    assert!(camera.is_updatable());
}

#[test]
fn a_device_without_an_id_is_not_read() {
    let nameless = fields(vec![("Name", Value::from("Ghost"))]);
    assert_eq!(Device::from_fields(&nameless), None);
}

#[test]
fn a_release_reads_its_sha256_among_the_checksums() {
    let release = release();
    assert_eq!(release.version, "1.2.4");
    assert_eq!(release.sha256.as_deref(), Some(CAMERA_SHA256));
    assert_eq!(release.urgency, Urgency::Medium);
    assert_eq!(release.size, 10);
    assert_eq!(release.locations.len(), 1);
    assert!(!release.is_urgent());
}

#[test]
fn a_high_or_critical_release_or_one_fixing_a_cve_is_urgent() {
    for urgency in [3, 4] {
        assert!(
            Release::from_fields(&release_fields(urgency, &[]))
                .unwrap()
                .is_urgent()
        );
    }
    let fixes = Release::from_fields(&release_fields(1, &["CVE-2026-12345"])).unwrap();
    assert!(fixes.is_urgent());
}

#[test]
fn a_row_carries_what_the_page_needs_and_never_where_the_file_comes_from() {
    let firmware = shown(&state(vec![update(camera())]));
    assert_eq!(
        firmware.rows,
        vec![json!({
            "id": CAMERA_ID,
            "name": "Integrated Webcam",
            "from": "1.2.2",
            "to": "1.2.4",
            "summary": "Firmware for the ACME Corp Integrated Webcam",
            "notes": ["Fixes another bug with the flux capacitor to prevent time going backwards."],
            "size": 10,
            "urgent": false,
            "restart": "none",
            "unavailable": null,
            "skipped": false,
            "action": "install",
        })]
    );
    assert_eq!(firmware.summary["count"], 1);
}

#[test]
fn an_update_whose_release_asks_the_user_to_act_is_hidden() {
    for key in ["UpdateMessage", "UpdateImage"] {
        let asking = fields(vec![
            ("Version", Value::from("1.2.4")),
            (key, Value::from(REPLUG)),
        ]);
        let update = FirmwareUpdate {
            device: camera(),
            release: Release::from_fields(&asking).unwrap(),
        };
        assert!(shown(&state(vec![update])).rows.is_empty());
    }
}

#[test]
fn a_message_fwupd_copied_onto_the_device_does_not_hide_the_update() {
    let told_once = Device::from_fields(&camera_fields(Some(REPLUG))).unwrap();
    assert_eq!(shown(&state(vec![update(told_once)])).rows.len(), 1);
}

#[test]
fn the_revocation_list_finishes_at_the_next_restart() {
    let dbx = device("dbx", "UEFI dbx", "uefi_dbx", DBX_FLAGS);
    let firmware = shown(&state(vec![update(dbx)]));
    assert_eq!(firmware.rows[0]["name"], "Secure Boot revocation list");
    assert_eq!(firmware.rows[0]["restart"], "to_finish");
}

#[test]
fn a_device_that_needs_a_shutdown_says_so() {
    let dock = device("dock", "Dock", "test", UPDATABLE_SUPPORTED | NEEDS_SHUTDOWN);
    assert_eq!(
        shown(&state(vec![update(dock)])).rows[0]["restart"],
        "shutdown"
    );
}

#[test]
fn a_restart_fwupd_names_only_after_the_update_still_counts() {
    let before = device("cam", "Webcam", "test", UPDATABLE_SUPPORTED).restart();
    let after = device("cam", "Webcam", "test", UPDATABLE_SUPPORTED | NEEDS_REBOOT).restart();
    assert_eq!(before.max(after), Restart::ToFinish);
    assert_eq!(Restart::Shutdown.max(after), Restart::Shutdown);
    assert_eq!(before.max(Restart::None), Restart::None);
}

#[test]
fn kek_and_pk_updates_are_hidden_with_smoothie_keys_since_only_smoothie_signs_for_its_platform_key()
{
    let own_keys = Machine {
        smoothie_keys: true,
    };
    for (name, plugin) in [("KEK CA", "uefi_kek"), ("Platform Key", "uefi_pk")] {
        let state = state(vec![update(device(name, name, plugin, KEK_CA_FLAGS))]);
        assert!(
            Firmware::shown(&state, own_keys, &Failures::default())
                .rows
                .is_empty()
        );
        assert_eq!(shown(&state).rows.len(), 1);
    }
}

#[test]
fn database_updates_stay_shown_with_smoothie_keys_since_they_are_signed_by_microsofts_enrolled_kek()
{
    let own_keys = Machine {
        smoothie_keys: true,
    };
    let db = device("db", "UEFI CA", "uefi_db", DB_CA_FLAGS);
    let dbx = device("dbx", "UEFI dbx", "uefi_dbx", DBX_FLAGS);
    let firmware = Firmware::shown(
        &state(vec![update(db), update(dbx)]),
        own_keys,
        &Failures::default(),
    );
    assert_eq!(firmware.rows.len(), 2);
}

#[test]
fn a_problem_fwupd_names_makes_the_update_unavailable() {
    let held_back = system_firmware(UPDATABLE_HIDDEN, REQUIRE_AC_POWER);
    let row = &shown(&state(vec![update(held_back)])).rows[0];
    assert_eq!(row["name"], "System firmware");
    assert_eq!(row["unavailable"], "Plug in the charger to update");
    assert_eq!(row["action"], Json::Null);
}

#[test]
fn a_hidden_device_without_a_named_problem_is_left_out() {
    let kek = device("kek", "Key Exchange Key", "uefi_kek", KEK_FLAGS);
    assert!(shown(&state(vec![update(kek)])).rows.is_empty());
}

#[test]
fn a_release_that_failed_twice_is_skipped_and_not_counted() {
    let failures = Failures::parse(&format!("{CAMERA_ID}\t1.2.4\t2\n"));
    let firmware = Firmware::shown(
        &state(vec![update(camera())]),
        Machine::default(),
        &failures,
    );
    assert_eq!(firmware.rows[0]["skipped"], true);
    assert_eq!(firmware.rows[0]["action"], Json::Null);
    assert_eq!(firmware.summary["count"], 0);
}

#[test]
fn waiting_firmware_leaves_skipped_releases_out_of_the_count_and_the_urgent_ones() {
    let urgent_release = Release::from_fields(&release_fields(4, &[])).unwrap();
    let dbx = device("dbx", "UEFI dbx", "uefi_dbx", DBX_FLAGS);
    let updates = vec![
        FirmwareUpdate {
            device: camera(),
            release: urgent_release.clone(),
        },
        FirmwareUpdate {
            device: dbx,
            release: urgent_release,
        },
    ];
    let failures = Failures::parse("dbx\t1.2.4\t2\n");
    let firmware = Firmware::shown(&state(updates), Machine::default(), &failures);
    assert_eq!(
        FirmwareWaiting::of(&firmware.offered),
        FirmwareWaiting {
            count: 1,
            bytes: 10,
            restart: false,
            urgent: vec![UrgentRelease {
                device: CAMERA_ID.to_string(),
                version: "1.2.4".to_string(),
            }],
        }
    );
}

#[test]
fn waiting_firmware_counts_what_the_page_shows() {
    let kek = device("kek", "Key Exchange Key", "uefi_kek", KEK_FLAGS);
    let held_back = system_firmware(UPDATABLE_HIDDEN, REQUIRE_AC_POWER);
    let firmware = shown(&state(vec![
        update(camera()),
        update(kek),
        update(held_back),
    ]));
    let waiting = FirmwareWaiting::of(&firmware.offered);
    assert_eq!(waiting.count, 2);
    assert_eq!(firmware.summary["count"], 2);
    assert!(waiting.urgent.is_empty());
    assert!(FirmwareWaiting::of(&Firmware::unavailable().offered).is_empty());
}

#[test]
fn an_update_nobody_can_start_soon_is_shown_but_not_counted_as_waiting() {
    for problem in [UPDATE_PENDING, FIRMWARE_LOCKED] {
        let firmware = shown(&state(vec![update(system_firmware(
            UPDATABLE_HIDDEN,
            problem,
        ))]));
        assert_eq!(firmware.rows.len(), 1);
        assert!(firmware.rows[0]["unavailable"].is_string());
        assert_eq!(firmware.summary["count"], 0);
        assert!(FirmwareWaiting::of(&firmware.offered).is_empty());
    }
}

#[test]
fn the_lvfs_remote_says_when_updates_were_last_checked() {
    let remotes = [
        remote("fwupd-tests", true, NEVER_DOWNLOADED),
        remote("lvfs", true, LVFS_CHECKED),
    ];
    assert_eq!(
        remotes::lvfs_checked(&remotes),
        UNIX_EPOCH.checked_add(Duration::from_secs(LVFS_CHECKED))
    );
    assert_eq!(
        remotes::lvfs_checked(&[remote("lvfs", true, NEVER_DOWNLOADED)]),
        None
    );
    assert_eq!(
        remotes::lvfs_checked(&[remote("lvfs", false, LVFS_CHECKED)]),
        None
    );
}

#[test]
fn the_maker_note_shows_once_checked_without_system_firmware_metadata() {
    let checked = shown(&state(Vec::new()));
    assert_eq!(
        checked.summary["maker_note"],
        "This computer's maker doesn't publish firmware updates for Linux"
    );
    let mut published = state(Vec::new());
    published.devices.push(system_firmware(SUPPORTED, 0));
    assert_eq!(shown(&published).summary["maker_note"], Json::Null);
    let mut named_alike = state(Vec::new());
    named_alike.devices.push(device(
        "firmware",
        "System Firmware",
        "uefi_capsule",
        SUPPORTED,
    ));
    assert_eq!(
        shown(&named_alike).summary["maker_note"],
        "This computer's maker doesn't publish firmware updates for Linux"
    );
    let never_checked = FwupdState::default();
    assert_eq!(shown(&never_checked).summary["maker_note"], Json::Null);
    assert_eq!(shown(&never_checked).summary["checked"], Json::Null);
}

fn history_entry(flags: u64, update_state: u32, modified: u64) -> Fields {
    fields(vec![
        ("DeviceId", Value::from(CAMERA_ID)),
        ("Name", Value::from("Integrated Webcam")),
        ("Plugin", Value::from("test")),
        ("Flags", Value::from(flags)),
        ("UpdateState", Value::from(update_state)),
        ("Modified", Value::from(modified)),
    ])
}

#[test]
fn the_last_result_is_the_newest_ended_update_that_finished_while_starting() {
    let boot_time = UPDATABLE_SUPPORTED | NEEDS_REBOOT;
    let history = [
        history_entry(boot_time, 3, 100),
        history_entry(boot_time | NEEDS_SHUTDOWN, 2, 300),
        history_entry(boot_time, 4, 400),
    ];
    let mut fwupd = state(Vec::new());
    fwupd.last_result = history::last_result(&history);
    assert_eq!(
        shown(&fwupd).summary["last_result"],
        json!({"device": CAMERA_ID, "name": "Integrated Webcam", "ok": true, "at": 300})
    );
}

#[test]
fn an_update_that_finished_live_is_not_a_last_result() {
    let live = [history_entry(CAMERA_HISTORY_FLAGS, 2, 1_797_699_708)];
    assert_eq!(history::last_result(&live), None);
}

#[test]
fn nothing_known_shows_no_rows_and_never_up_to_date() {
    for (unknown, state) in [
        (Firmware::reading(), "reading"),
        (Firmware::unavailable(), "unavailable"),
    ] {
        assert!(unknown.rows.is_empty());
        assert_eq!(
            unknown.summary,
            json!({"state": state, "count": 0, "checked": null, "last_result": null, "maker_note": null})
        );
    }
    assert_eq!(shown(&state(Vec::new())).summary["state"], "ready");
}

#[test]
fn checked_is_the_later_of_the_list_written_and_the_last_successful_refresh() {
    let at = |seconds| UNIX_EPOCH.checked_add(Duration::from_secs(seconds));
    assert_eq!(refresh::last_checked(at(100), at(500)), at(500));
    assert_eq!(refresh::last_checked(at(500), at(100)), at(500));
    assert_eq!(refresh::last_checked(at(100), None), at(100));
    assert_eq!(refresh::last_checked(None, at(500)), None);
}

#[test]
fn only_a_refresh_that_downloaded_and_exited_counts() {
    let run = |result: &str, exited_micros| RefreshRun {
        result: result.to_string(),
        exited_micros,
        status: 0,
    };
    let up_to_date = RefreshRun {
        status: 2,
        ..run("success", 1_797_699_579_250_000)
    };
    assert_eq!(up_to_date.succeeded_at(), None);
    assert_eq!(
        run("success", 1_797_699_579_250_000).succeeded_at(),
        UNIX_EPOCH.checked_add(Duration::from_millis(1_797_699_579_250))
    );
    assert_eq!(run("success", 0).succeeded_at(), None);
    assert_eq!(run("exit-code", 1_797_699_579_250_000).succeeded_at(), None);
}

fn method_error(name: &str) -> zbus::Error {
    let reply = Message::method_call("/", "GetUpgrades")
        .unwrap()
        .build(&())
        .unwrap();
    zbus::Error::MethodError(OwnedErrorName::try_from(name).unwrap(), None, reply)
}

#[test]
fn fwupd_finding_nothing_is_an_empty_answer() {
    for name in [
        "org.freedesktop.fwupd.NothingToDo",
        "org.freedesktop.fwupd.NotSupported",
        "org.freedesktop.fwupd.NotFound",
    ] {
        assert!(
            bus::answered_or_nothing(Err(method_error(name)))
                .unwrap()
                .is_empty()
        );
    }
    let refused = bus::answered_or_nothing(Err(method_error("org.freedesktop.fwupd.Internal")));
    assert!(refused.is_err());
}

#[test]
fn fwupd_missing_or_unstartable_is_told_apart_from_other_failures() {
    for name in [
        "org.freedesktop.DBus.Error.ServiceUnknown",
        "org.freedesktop.DBus.Error.NameHasNoOwner",
        "org.freedesktop.DBus.Error.Spawn.ChildExited",
    ] {
        assert!(bus::is_not_there(&method_error(name)));
    }
    assert!(!bus::is_not_there(&method_error(
        "org.freedesktop.DBus.Error.AccessDenied"
    )));
    assert!(!bus::is_not_there(&zbus::Error::InvalidReply));
}

fn signals_after(waits: Vec<Duration>) -> impl Stream<Item = ()> {
    stream::iter(waits).then(time::sleep)
}

#[tokio::test(start_paused = true)]
async fn a_burst_is_read_once_it_has_been_quiet_for_half_a_second() {
    let started = Instant::now();
    let burst = [0, 100, 100].map(Duration::from_millis).to_vec();
    let mut changes = pin!(signals_after(burst).chain(stream::pending()));
    assert!(watch::settled_after_a_burst(&mut changes).await);
    assert_eq!(started.elapsed(), Duration::from_millis(700));
}

#[tokio::test(start_paused = true)]
async fn a_burst_that_keeps_going_is_read_two_seconds_after_it_began() {
    let started = Instant::now();
    let endless = stream::repeat(Duration::from_millis(300)).then(time::sleep);
    let mut changes = pin!(endless);
    assert!(watch::settled_after_a_burst(&mut changes).await);
    assert_eq!(started.elapsed(), Duration::from_millis(2300));
}

#[tokio::test(start_paused = true)]
async fn signals_that_end_end_the_watch() {
    let mut ended = pin!(signals_after(vec![Duration::from_millis(100)]));
    assert!(!watch::settled_after_a_burst(&mut ended).await);
    let mut nothing = pin!(stream::empty::<()>());
    assert!(!watch::settled_after_a_burst(&mut nothing).await);
}

#[test]
fn rows_are_sorted_by_name() {
    let dbx = device("dbx", "UEFI dbx", "uefi_dbx", DBX_FLAGS);
    let names: Vec<Json> = shown(&state(vec![update(dbx), update(camera())]))
        .rows
        .iter()
        .map(|row| row["name"].clone())
        .collect();
    assert_eq!(
        names,
        [
            json!("Integrated Webcam"),
            json!("Secure Boot revocation list")
        ]
    );
}
