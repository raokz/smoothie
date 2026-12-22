use std::cell::Cell;
use std::cell::RefCell;
use std::env;
use std::process;

use super::*;
use crate::firmware::UrgentRelease;

const DAY: Duration = Duration::from_hours(24);
const POSTED: &str = "posted";
const URGENT: &str = "posted as urgent";
const FIRMWARE: &str = "posted as firmware";
const URGENT_FIRMWARE: &str = "posted as urgent firmware";
const WITHDRAWN: &str = "withdrawn";

struct FakeMachine {
    posted_file: PathBuf,
    upgraded: Cell<Option<SystemTime>>,
    pacman_runs: Cell<bool>,
    pacman_starts_while_lists_download: bool,
    waits: fn() -> Result<Waiting, UpdateNoticeError>,
    firmware: fn() -> FirmwareWaiting,
    firmware_read_fails: bool,
    core: fn() -> Result<(), UpdateNoticeError>,
    told: RefCell<Vec<&'static str>>,
}

impl FakeMachine {
    fn new(test: &str) -> FakeMachine {
        let posted_file =
            env::temp_dir().join(format!("smoothie-update-notice-{}-{test}", process::id()));
        fs::remove_file(&posted_file).ok();
        FakeMachine {
            posted_file,
            upgraded: Cell::new(None),
            pacman_runs: Cell::new(false),
            pacman_starts_while_lists_download: false,
            waits: || Ok(Waiting::Update),
            firmware: FirmwareWaiting::default,
            firmware_read_fails: false,
            core: || Ok(()),
            told: RefCell::default(),
        }
    }

    fn posted(self, days_ago: u32) -> FakeMachine {
        remembered(&self.posted_file, self.now() - days_ago * DAY, &[]).unwrap();
        self
    }

    fn posted_firmware_only(self, days_ago: u32) -> FakeMachine {
        let marks = [firmware_only_mark()];
        remembered(&self.posted_file, self.now() - days_ago * DAY, &marks).unwrap();
        self
    }

    fn upgraded(self, days_ago: u32) -> FakeMachine {
        self.upgraded.set(Some(self.now() - days_ago * DAY));
        self
    }

    fn check(&self) -> Result<UpdateNotice, UpdateNoticeError> {
        checked_on(self, &self.posted_file)
    }
}

impl Drop for FakeMachine {
    fn drop(&mut self) {
        fs::remove_file(&self.posted_file).ok();
    }
}

impl Machine for FakeMachine {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + 1000 * DAY
    }

    fn last_upgrade(&self) -> Option<SystemTime> {
        self.upgraded.get()
    }

    fn pacman_is_running(&self) -> bool {
        self.pacman_runs.get()
    }

    fn waiting(&self) -> Result<Waiting, UpdateNoticeError> {
        if self.pacman_starts_while_lists_download {
            self.pacman_runs.set(true);
        }
        (self.waits)()
    }

    fn firmware_waiting(&self) -> Option<FirmwareWaiting> {
        (!self.firmware_read_fails).then(self.firmware)
    }

    fn post(&self, wording: Wording) -> Result<(), UpdateNoticeError> {
        (self.core)()?;
        let told = match (wording.urgent, wording.firmware_only) {
            (false, false) => POSTED,
            (true, false) => URGENT,
            (false, true) => FIRMWARE,
            (true, true) => URGENT_FIRMWARE,
        };
        self.told.borrow_mut().push(told);
        Ok(())
    }

    fn withdraw(&self) -> Result<(), UpdateNoticeError> {
        (self.core)()?;
        self.told.borrow_mut().push(WITHDRAWN);
        Ok(())
    }
}

#[test]
fn a_waiting_update_is_told_once_a_week() {
    let machine = FakeMachine::new("weekly");
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(*machine.told.borrow(), [POSTED]);

    let machine = FakeMachine::new("week-later").posted(7).upgraded(8);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
}

#[test]
fn nothing_is_told_within_a_week_of_an_update() {
    let machine = FakeMachine::new("just-updated").upgraded(6);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert!(machine.told.borrow().is_empty());
}

#[test]
fn a_notice_is_withdrawn_once_the_system_was_updated() {
    let machine = FakeMachine::new("withdrawn").posted(3).upgraded(1);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(*machine.told.borrow(), [WITHDRAWN]);
}

#[test]
fn nothing_is_told_while_pacman_runs() {
    let machine = FakeMachine::new("pacman-runs");
    machine.pacman_runs.set(true);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);

    let mut machine = FakeMachine::new("pacman-starts");
    machine.pacman_starts_while_lists_download = true;
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert!(machine.told.borrow().is_empty());
}

#[test]
fn only_a_notice_that_core_posted_is_remembered() {
    let no_core = || Err(UpdateNoticeError::NoCore(io::ErrorKind::NotFound.into()));
    let mut machine = FakeMachine::new("no-core");
    machine.core = no_core;
    assert_eq!(machine.check().unwrap_err().exit(), CheckExit::Success);
    machine.core = || Ok(());
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
}

#[test]
fn offline_and_nothing_waiting_are_asked_again_at_the_next_check() {
    let mut machine = FakeMachine::new("asked-again");
    machine.waits = || Err(SyncError::Offline.into());
    assert_eq!(machine.check().unwrap_err().exit(), CheckExit::Success);
    machine.waits = || Ok(Waiting::Nothing);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NothingWaiting);
    machine.waits = || Ok(Waiting::Update);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
}

#[test]
fn a_time_in_the_future_never_silences_the_notice() {
    let machine = FakeMachine::new("future");
    remembered(&machine.posted_file, machine.now() + 400 * DAY, &[]).unwrap();
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
}

fn urgent(release: &str) -> Waiting {
    Waiting::Urgent {
        release: release.to_string(),
    }
}

#[test]
fn an_urgent_release_is_told_at_once_and_then_weekly() {
    let mut machine = FakeMachine::new("urgent").posted(1).upgraded(2);
    machine.waits = || Ok(urgent("2026.12.20"));
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    machine.waits = || Ok(urgent("2026.12.22"));
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(*machine.told.borrow(), [URGENT, URGENT]);

    let mut machine = FakeMachine::new("urgent-while-pacman-runs");
    machine.waits = || Ok(urgent("2026.12.20"));
    machine.pacman_starts_while_lists_download = true;
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
}

#[test]
fn a_release_is_urgent_for_machines_older_than_the_last_urgent_one() {
    let waiting = |installed: &str, provides: &str| {
        let installed = format!("%NAME%\nsmoothie-system\n\n%VERSION%\n{installed}\n\n");
        let offered = format!(
            "%NAME%\nsmoothie-system\n\n%VERSION%\n2026.12.22-1\n\n%PROVIDES%\n{provides}\n\n"
        );
        waiting_in(&PackageDbs::of_descs(
            &[("smoothie-system", &installed)],
            &[("smoothie-system", &offered)],
        ))
    };
    let urgent = "smoothie-urgent=2026.12.20";
    assert_eq!(
        waiting("2026.12.18-1", urgent),
        Waiting::Urgent {
            release: "2026.12.20".to_string()
        }
    );
    assert_eq!(waiting("2026.12.20-1", urgent), Waiting::Update);
    assert_eq!(waiting("2026.12.18-1", "something-else"), Waiting::Update);
    assert_eq!(waiting("2026.12.22-1", urgent), Waiting::Nothing);
}

fn firmware(count: usize, urgent: &[&str]) -> FirmwareWaiting {
    FirmwareWaiting {
        count,
        urgent: urgent
            .iter()
            .map(|version| UrgentRelease {
                device: "camera".to_string(),
                version: (*version).to_string(),
            })
            .collect(),
        ..FirmwareWaiting::default()
    }
}

#[test]
fn firmware_alone_is_told_as_a_firmware_update() {
    let mut machine = FakeMachine::new("firmware-only");
    machine.waits = || Ok(Waiting::Nothing);
    machine.firmware = || firmware(1, &[]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(*machine.told.borrow(), [FIRMWARE]);
}

#[test]
fn packages_and_firmware_together_are_one_smoothie_update() {
    let mut machine = FakeMachine::new("packages-and-firmware");
    machine.firmware = || firmware(2, &[]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(*machine.told.borrow(), [POSTED]);

    let machine = FakeMachine::new("packages-only");
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(*machine.told.borrow(), [POSTED]);
}

#[test]
fn neither_packages_nor_firmware_waiting_tells_nothing() {
    let mut machine = FakeMachine::new("nothing-at-all");
    machine.waits = || Ok(Waiting::Nothing);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NothingWaiting);
    assert!(machine.told.borrow().is_empty());
}

#[test]
fn each_urgent_firmware_release_is_told_at_once_and_only_once() {
    let mut machine = FakeMachine::new("urgent-firmware").posted(1).upgraded(2);
    machine.waits = || Ok(Waiting::Nothing);
    machine.firmware = || firmware(1, &["1.2.4"]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    machine.firmware = || firmware(2, &["1.2.4", "1.2.5"]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    machine.firmware = || firmware(1, &["1.2.5"]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(*machine.told.borrow(), [URGENT_FIRMWARE, URGENT_FIRMWARE]);
}

#[test]
fn urgent_firmware_beside_packages_is_an_important_smoothie_update() {
    let mut machine = FakeMachine::new("urgent-firmware-and-packages")
        .posted(1)
        .upgraded(2);
    machine.firmware = || firmware(1, &["1.2.4"]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(*machine.told.borrow(), [URGENT]);
}

#[test]
fn an_urgent_release_told_before_firmware_was_counted_is_still_known() {
    let mut machine = FakeMachine::new("old-urgent-file").upgraded(30);
    remembered(
        &machine.posted_file,
        machine.now() - DAY,
        &["2026.12.20".to_string()],
    )
    .unwrap();
    machine.waits = || Ok(urgent("2026.12.20"));
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    machine.firmware = || firmware(1, &["1.2.4"]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(*machine.told.borrow(), [URGENT]);
}

impl FakeMachine {
    fn posted_again(&self, days_ago: u32) {
        let marks = marks_posted(&self.posted_file);
        remembered(&self.posted_file, self.now() - days_ago * DAY, &marks).unwrap();
    }
}

#[test]
fn a_smoothie_notice_is_withdrawn_once_only_firmware_waits_and_the_firmware_notice_waits_its_week()
{
    let mut machine = FakeMachine::new("firmware-still-waits")
        .posted(3)
        .upgraded(1);
    machine.waits = || Ok(Waiting::Nothing);
    machine.firmware = || firmware(1, &[]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(*machine.told.borrow(), [WITHDRAWN]);
    machine.posted_again(7);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(*machine.told.borrow(), [WITHDRAWN, FIRMWARE]);
}

#[test]
fn a_firmware_notice_waits_its_week_before_packages_are_told_too() {
    let mut machine = FakeMachine::new("then-packages")
        .posted_firmware_only(1)
        .upgraded(10);
    machine.firmware = || firmware(1, &[]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert!(machine.told.borrow().is_empty());
    machine.posted_again(7);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(*machine.told.borrow(), [POSTED]);
}

#[test]
fn upgrades_while_firmware_waits_tell_nothing_more_than_weekly() {
    let mut machine = FakeMachine::new("upgrade-cycles").posted(1).upgraded(0);
    machine.firmware = || firmware(1, &[]);
    machine.waits = || Ok(Waiting::Nothing);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    machine.waits = || Ok(Waiting::Update);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    machine.waits = || Ok(Waiting::Nothing);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(*machine.told.borrow(), [WITHDRAWN]);
}

#[test]
fn a_recent_system_update_does_not_hold_back_a_firmware_notice() {
    let mut machine = FakeMachine::new("firmware-after-upgrade").upgraded(1);
    machine.waits = || Ok(Waiting::Nothing);
    machine.firmware = || firmware(1, &[]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(*machine.told.borrow(), [FIRMWARE]);
}

#[test]
fn a_firmware_notice_stays_when_fwupd_does_not_answer() {
    let mut machine = FakeMachine::new("fwupd-silent").posted_firmware_only(3);
    machine.waits = || Ok(Waiting::Nothing);
    machine.firmware_read_fails = true;
    assert_eq!(machine.check().unwrap(), UpdateNotice::NothingWaiting);
    assert!(machine.told.borrow().is_empty());
    assert!(machine.posted_file.exists());
}

#[test]
fn a_firmware_notice_is_withdrawn_once_the_firmware_was_installed() {
    let mut machine = FakeMachine::new("firmware-installed").posted_firmware_only(3);
    machine.waits = || Ok(Waiting::Nothing);
    machine.firmware = || firmware(1, &[]);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    machine.firmware = FirmwareWaiting::default;
    assert_eq!(machine.check().unwrap(), UpdateNotice::NothingWaiting);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NothingWaiting);
    assert_eq!(*machine.told.borrow(), [WITHDRAWN]);
}
