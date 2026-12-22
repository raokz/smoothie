use std::collections::HashMap;
use std::sync::mpsc;

use serde_json::Value as Json;
use serde_json::json;
use zbus::Message;
use zbus::names::OwnedErrorName;
use zbus::zvariant::Value;

use super::DOCK;
use super::dock_target;
use crate::firmware::flags::HeldBack;
use crate::firmware::install::code::Refusal;
use crate::firmware::install::ending::Ending;
use crate::firmware::install::fwupd_session;
use crate::firmware::install::status::FwupdStatus;
use crate::firmware::install::status::Heard;
use crate::firmware::install::status::InstallPhase;
use crate::job::After;
use crate::job::Progress;
use crate::job::Report;
use crate::job::Run;
use crate::job::Stage;

const UNTOUCHED: Ending = Ending::InstallFailed {
    touched_the_device: false,
};

fn method_error(name: &str, message: &str) -> zbus::Error {
    let reply = Message::method_call("/", "Install")
        .unwrap()
        .build(&())
        .unwrap();
    let name = OwnedErrorName::try_from(format!("org.freedesktop.fwupd.{name}")).unwrap();
    zbus::Error::MethodError(name, Some(message.to_string()), reply)
}

fn phase_after(statuses: &[FwupdStatus]) -> InstallPhase {
    let mut phase = InstallPhase::default();
    for status in statuses {
        phase.heard(Heard::Status(*status));
    }
    phase
}

fn before_the_password() -> InstallPhase {
    phase_after(&[FwupdStatus::Loading])
}

fn past_the_password() -> InstallPhase {
    phase_after(&[FwupdStatus::WaitingForAuth, FwupdStatus::Decompressing])
}

fn writing() -> InstallPhase {
    phase_after(&[FwupdStatus::WaitingForAuth, FwupdStatus::DeviceWrite])
}

fn ending_of(name: &str, phase: InstallPhase) -> Ending {
    Ending::of_install_error(&method_error(name, "fwupd said no"), phase)
}

fn ended(ending: Ending) -> Json {
    let mut progress = Progress::for_firmware("job-1".to_string(), "USB-C Dock", DOCK, 10);
    ending.applied_to(&mut progress);
    progress.to_json()
}

#[test]
fn a_device_that_went_away_is_said_plainly_and_not_counted() {
    let gone = ending_of("NotFound", past_the_password());
    assert_eq!(
        gone,
        Ending::Refused(Refusal::blocked("The device isn't connected."))
    );
    assert!(!gone.counts_against_the_release());
}

#[test]
fn fwupds_missing_signed_loader_says_secure_boot_and_is_not_counted() {
    let error = method_error(
        "NotFound",
        "/usr/lib/fwupd/efi/fwupdx64.efi.signed cannot be found",
    );
    let unsigned = Ending::of_install_error(&error, past_the_password());
    assert_eq!(
        unsigned,
        Ending::Refused(Refusal::blocked(
            "The firmware updater isn't signed for Secure Boot yet."
        ))
    );
    assert!(!unsigned.counts_against_the_release());
}

#[test]
fn a_version_already_on_the_device_is_stale_and_not_counted() {
    for name in ["VersionSame", "VersionNewer"] {
        let ending = ending_of(name, past_the_password());
        assert_eq!(ending, Ending::Refused(Refusal::stale()), "{name}");
        assert!(!ending.counts_against_the_release());
    }
    assert_eq!(
        ended(Ending::Refused(Refusal::stale()))["error"]["code"],
        "stale"
    );
}

#[test]
fn a_device_needing_a_step_of_its_own_is_said_plainly_and_not_counted() {
    let checking = ending_of("NeedsUserAction", before_the_password());
    assert_eq!(
        checking,
        Ending::NeedsUserAction {
            maybe_changed: false
        }
    );
    let detached = ending_of("NeedsUserAction", past_the_password());
    assert_eq!(
        detached,
        Ending::NeedsUserAction {
            maybe_changed: true
        }
    );
    assert_eq!(ending_of("NeedsUserAction", writing()), detached);
    let said = ended(detached);
    assert_eq!(said["error"]["code"], "blocked");
    assert!(
        said["error"]["msg"]
            .as_str()
            .unwrap()
            .contains("on the device itself")
    );
    assert_eq!(said["outcome"]["unchanged"], false);
    assert!(!detached.counts_against_the_release());
}

#[test]
fn power_and_busy_refusals_reuse_the_rows_lines_and_are_not_counted() {
    let cases = [
        ("AcPowerRequired", HeldBack::NoCharger),
        ("BatteryLevelTooLow", HeldBack::LowBattery),
        ("AlreadyPending", HeldBack::UpdatePending),
        ("Busy", HeldBack::InUse),
        ("NotReachable", HeldBack::Unreachable),
    ];
    for (name, reason) in cases {
        let ending = ending_of(name, past_the_password());
        assert_eq!(
            ending,
            Ending::Refused(Refusal::held_back(reason)),
            "{name}"
        );
        assert!(!ending.counts_against_the_release());
    }
}

#[test]
fn a_password_not_given_or_no_polkit_is_auth_refused_and_not_counted() {
    for name in ["AuthFailed", "PermissionDenied", "AuthExpired"] {
        let ending = ending_of(name, phase_after(&[FwupdStatus::WaitingForAuth]));
        assert_eq!(ending, Ending::PasswordRefused, "{name}");
        assert!(!ending.counts_against_the_release());
    }
    let refused = ended(Ending::PasswordRefused);
    assert_eq!(refused["stage"], "canceled");
    assert_eq!(refused["error"]["code"], "auth_refused");
    assert_eq!(
        refused["error"]["msg"],
        "The update wasn't allowed: the password wasn't given. Nothing was changed on your device."
    );
}

#[test]
fn a_broken_system_or_a_stopped_fwupd_fails_without_counting() {
    let broken = ending_of("BrokenSystem", past_the_password());
    assert_eq!(broken, UNTOUCHED);
    assert!(!broken.counts_against_the_release());
    for phase in [past_the_password(), writing()] {
        let stopped =
            Ending::of_install_error(&method_error("Internal", "daemon was stopped"), phase);
        assert_eq!(
            stopped,
            Ending::InstallCutOff {
                touched_the_device: phase.touched_the_device()
            }
        );
        assert!(!stopped.counts_against_the_release());
    }
    assert_eq!(
        ending_of("NothingToDo", past_the_password()),
        Ending::Refused(Refusal::stale())
    );
}

#[test]
fn only_a_failure_of_the_release_itself_counts_toward_skipping_it() {
    for name in [
        "InvalidFile",
        "InvalidData",
        "SignatureInvalid",
        "Read",
        "Write",
    ] {
        assert!(
            ending_of(name, before_the_password()).counts_against_the_release(),
            "{name}"
        );
    }
    assert!(!ending_of("Internal", before_the_password()).counts_against_the_release());
    assert!(ending_of("Internal", past_the_password()).counts_against_the_release());
    assert!(ending_of("Internal", writing()).counts_against_the_release());
    for name in ["TimedOut", "NotSupported", "Internal"] {
        assert!(
            !ending_of(name, before_the_password()).counts_against_the_release(),
            "{name}"
        );
        assert!(
            ending_of(name, past_the_password()).counts_against_the_release(),
            "{name}"
        );
        assert!(
            ending_of(name, writing()).counts_against_the_release(),
            "{name}"
        );
    }
    assert!(!ending_of("NotFound", writing()).counts_against_the_release());
    let gone = zbus::Error::Failure("the bus went away".to_string());
    let cut_off = Ending::of_install_error(&gone, writing());
    assert_eq!(
        cut_off,
        Ending::InstallCutOff {
            touched_the_device: true
        }
    );
    assert!(!cut_off.counts_against_the_release());
}

#[test]
fn the_failure_text_says_whether_the_device_was_changed() {
    let untouched = ended(ending_of("Write", before_the_password()));
    assert_eq!(untouched["stage"], "failed");
    assert_eq!(untouched["error"]["code"], "firmware_failed");
    let untouched_text = untouched["error"]["msg"].as_str().unwrap();
    assert!(untouched_text.ends_with("Nothing was changed on your device."));
    assert_eq!(untouched["outcome"]["unchanged"], true);
    for touched in [
        ending_of("Write", writing()),
        ending_of("NotFound", writing()),
    ] {
        let shown = ended(touched);
        let text = shown["error"]["msg"].as_str().unwrap();
        assert!(text.contains("Keep the computer plugged in"), "{touched:?}");
        assert_eq!(shown["outcome"]["unchanged"], false);
    }
}

#[test]
fn the_install_starts_once_fwupd_moves_past_the_password_and_writes_count_as_touching() {
    let mut phase = InstallPhase::default();
    phase.heard(Heard::Status(FwupdStatus::Loading));
    assert!(!phase.is_installing());
    phase.heard(Heard::Status(FwupdStatus::from(11)));
    assert!(!phase.is_installing());
    phase.heard(Heard::Status(FwupdStatus::Decompressing));
    assert!(phase.is_installing());
    assert!(!phase.touched_the_device());
    phase.heard(Heard::Status(FwupdStatus::from(5)));
    assert!(phase.touched_the_device());
}

#[test]
fn a_percentage_before_the_password_prompt_does_not_start_the_install() {
    let mut phase = InstallPhase::default();
    phase.heard(Heard::Percentage(40));
    assert!(!phase.is_installing());
    phase.heard(Heard::Status(FwupdStatus::WaitingForAuth));
    assert!(!phase.is_installing());
    phase.heard(Heard::Percentage(0));
    assert!(phase.is_installing());
    assert!(!phase.touched_the_device());
}

#[test]
fn fwupds_properties_changed_signal_gives_its_status_and_percentage() {
    let changed: HashMap<&str, Value<'_>> = HashMap::from([
        ("Status", Value::from(5_u32)),
        ("Percentage", Value::from(42_u32)),
        ("Tainted", Value::from(false)),
    ]);
    let invalidated: Vec<String> = Vec::new();
    let signal = |interface: &str| {
        Message::signal("/", "org.freedesktop.DBus.Properties", "PropertiesChanged")
            .unwrap()
            .build(&(interface, &changed, &invalidated))
            .unwrap()
    };
    assert_eq!(
        fwupd_session::told_changes(Ok(signal("org.freedesktop.fwupd"))),
        [
            Heard::Status(FwupdStatus::DeviceWrite),
            Heard::Percentage(42)
        ]
    );
    assert!(fwupd_session::told_changes(Ok(signal("org.freedesktop.DBus.Peer"))).is_empty());
}

#[test]
fn a_firmware_job_starts_getting_ready_and_ends_naming_the_restart() {
    let mut progress = dock_target().progress("job-1".to_string());
    let started = progress.to_json();
    assert_eq!(started["kind"], "firmware");
    assert_eq!(started["apps"], json!([DOCK]));
    assert_eq!(started["stage"], "plan");
    assert_eq!(started["cancellable"], true);
    progress.close_cancel();
    progress.enter(Stage::Install);
    progress.percent_done(50);
    let installing = progress.to_json();
    assert_eq!(installing["cancellable"], false);
    assert_eq!(installing["fraction"], 0.5);
    progress.done_needing(Some("to_finish"));
    let finished = progress.to_json();
    assert_eq!(finished["outcome"]["restart"], true);
    assert_eq!(finished["outcome"]["restart_when"], "to_finish");
    let mut no_restart = dock_target().progress("job-2".to_string());
    no_restart.done_needing(None);
    let finished = no_restart.to_json();
    assert_eq!(finished["outcome"]["restart"], false);
    assert!(finished["outcome"].get("restart_when").is_none());
}

fn ended_by_unwinding(progress: Progress) -> (Json, After) {
    let (reports, reported) = mpsc::channel();
    drop(Run::new(progress, move |report| {
        if let Report::Ended { job, after } = report {
            reports.send((job, after)).unwrap();
        }
    }));
    reported.recv().unwrap()
}

#[test]
fn a_firmware_job_that_stops_unexpectedly_never_claims_nothing_changed_once_writing_could_start() {
    let downloading = dock_target().progress("job-1".to_string());
    let (job, after) = ended_by_unwinding(downloading);
    assert_eq!(job["error"]["code"], "firmware_failed");
    assert_eq!(job["outcome"]["unchanged"], true);
    assert!(matches!(after, After::RereadFirmware));
    let mut installing = dock_target().progress("job-2".to_string());
    installing.close_cancel();
    let (job, _) = ended_by_unwinding(installing);
    assert_eq!(job["stage"], "failed");
    assert_eq!(job["error"]["code"], "firmware_failed");
    assert_eq!(job["outcome"]["unchanged"], false);
    let text = job["error"]["msg"].as_str().unwrap();
    assert!(!text.contains("Nothing was changed"));
    assert!(!text.contains("Your system is unchanged"));
}
