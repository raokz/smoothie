use std::cmp::Ordering;
use std::fs;
use std::io;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use std::time::SystemTime;

use serde_json::Value;
use serde_json::json;
use smoothie_core_proto::Role;
use smoothie_core_proto::client::CallError;
use smoothie_core_proto::client::Client;
use smoothie_core_proto::paths;
use smoothie_pacman::Relation;
use smoothie_pacman::vercmp;
use thiserror::Error;

use crate::check_exit::CheckExit;
use crate::firmware;
use crate::firmware::FirmwareWaiting;
use crate::live;
use crate::pacman::PackageDbs;
use crate::pacman::PackageDbsError;
use crate::pacman::last_full_upgrade;
use crate::plan::PrivateSync;
use crate::plan::SyncError;
use crate::plan::user_folder;

const AT_MOST_EVERY: Duration = Duration::from_hours(7 * 24);
const POSTED_FILE: &str = "smoothie/store/update-notice";
const WAITING: &str = "store.update_waiting";
const DONE: &str = "store.update_done";
const RELEASE_PACKAGE: &str = "smoothie-system";
const URGENT_RELEASE: &str = "smoothie-urgent";
const FIRMWARE_MARK: &str = "firmware";
const WORDING_MARK: &str = "wording";
const FIRMWARE_ONLY: &str = "firmware_only";
const WITHDRAWN: &str = "withdrawn";
const MARK_SEPARATOR: char = '\t';

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum UpdateNotice {
    NotDue,
    NothingWaiting,
    Posted,
}

#[derive(Debug, Error)]
pub(crate) enum UpdateNoticeError {
    #[error(transparent)]
    Sync(#[from] SyncError),
    #[error(transparent)]
    Packages(#[from] PackageDbsError),
    #[error("no core to tell: {0}")]
    NoCore(io::Error),
    #[error("core refused it: {0}")]
    Refused(CallError),
    #[error("remembering it in {}: {source}", path.display())]
    Remember { path: PathBuf, source: io::Error },
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Waiting {
    Nothing,
    Update,
    Urgent { release: String },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Wording {
    urgent: bool,
    firmware_only: bool,
}

trait Machine {
    fn now(&self) -> SystemTime;
    fn last_upgrade(&self) -> Option<SystemTime>;
    fn pacman_is_running(&self) -> bool;
    fn waiting(&self) -> Result<Waiting, UpdateNoticeError>;
    fn firmware_waiting(&self) -> Option<FirmwareWaiting>;
    fn post(&self, wording: Wording) -> Result<(), UpdateNoticeError>;
    fn withdraw(&self) -> Result<(), UpdateNoticeError>;
}

struct ThisMachine;

impl UpdateNoticeError {
    #[must_use]
    pub(crate) fn exit(&self) -> CheckExit {
        match self {
            UpdateNoticeError::Sync(SyncError::Offline) | UpdateNoticeError::NoCore(_) => {
                CheckExit::Success
            }
            UpdateNoticeError::Sync(_)
            | UpdateNoticeError::Packages(_)
            | UpdateNoticeError::Refused(_)
            | UpdateNoticeError::Remember { .. } => CheckExit::Failure,
        }
    }
}

impl Machine for ThisMachine {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn last_upgrade(&self) -> Option<SystemTime> {
        last_full_upgrade().map(SystemTime::from)
    }

    fn pacman_is_running(&self) -> bool {
        let running = live::pacman_is_running();
        if running {
            log::info!("pacman is running, or was cut off and left its lock");
        }
        running
    }

    fn waiting(&self) -> Result<Waiting, UpdateNoticeError> {
        PrivateSync::in_cache().refreshed()?;
        Ok(waiting_in(&live::read_now()?.packages))
    }

    fn firmware_waiting(&self) -> Option<FirmwareWaiting> {
        firmware::read_and_recorded()
    }

    fn post(&self, wording: Wording) -> Result<(), UpdateNoticeError> {
        told_to_core(
            WAITING,
            json!({ "urgent": wording.urgent, "firmware_only": wording.firmware_only }),
        )
    }

    fn withdraw(&self) -> Result<(), UpdateNoticeError> {
        told_to_core(DONE, json!({}))
    }
}

fn told_to_core(verb: &str, args: Value) -> Result<(), UpdateNoticeError> {
    let socket = paths::live_dir().join(paths::SOCKET);
    let mut core = Client::connect(&socket, Role::Ctl).map_err(UpdateNoticeError::NoCore)?;
    core.call(verb, args)
        .map_err(UpdateNoticeError::NoCore)?
        .map_err(UpdateNoticeError::Refused)?;
    Ok(())
}

fn waiting_in(packages: &PackageDbs) -> Waiting {
    let updates = packages.updates();
    if updates.is_empty() {
        return Waiting::Nothing;
    }
    let urgent = updates
        .iter()
        .find(|update| update.installed.name == RELEASE_PACKAGE)
        .and_then(|update| {
            let release = urgent_release(packages)?;
            (vercmp(update.installed.version, release) == Ordering::Less).then_some(release)
        });
    urgent.map_or(Waiting::Update, |release| Waiting::Urgent {
        release: release.to_string(),
    })
}

fn urgent_release(packages: &PackageDbs) -> Option<&str> {
    packages
        .available(RELEASE_PACKAGE)?
        .provides
        .lines()
        .map(Relation::of)
        .find(|provided| provided.name == URGENT_RELEASE)
        .map(|provided| provided.version)
}

pub(crate) fn checked() -> Result<UpdateNotice, UpdateNoticeError> {
    let posted_file = user_folder("XDG_STATE_HOME", ".local/state").join(POSTED_FILE);
    checked_on(&ThisMachine, &posted_file)
}

fn checked_on(
    machine: &impl Machine,
    posted_file: &Path,
) -> Result<UpdateNotice, UpdateNoticeError> {
    let packages = machine.waiting();
    let firmware = machine.firmware_waiting();
    withdrawn_once_nothing_waits(
        machine,
        posted_file,
        packages.as_ref().ok(),
        firmware.as_ref(),
    )?;
    let packages = packages?;
    let firmware = firmware.unwrap_or_default();
    let urgent = urgent_marks(&packages, &firmware);
    let Some(wording) = wording(&packages, &firmware, &urgent) else {
        return Ok(UpdateNotice::NothingWaiting);
    };
    let told = marks_posted(posted_file);
    let is_news = urgent.iter().any(|mark| !told.contains(mark));
    let due = a_week_passed(machine, posted_file, !wording.firmware_only);
    if !(is_news || due) || machine.pacman_is_running() {
        withdrawn_while_its_words_are_wrong(machine, posted_file, &told, wording)?;
        return Ok(UpdateNotice::NotDue);
    }
    machine.post(wording)?;
    let marks: Vec<String> = urgent.into_iter().chain(wording_mark(wording)).collect();
    remembered(posted_file, machine.now(), &marks).map_err(remember_failed(posted_file))?;
    Ok(UpdateNotice::Posted)
}

fn wording_mark(wording: Wording) -> Option<String> {
    wording.firmware_only.then(firmware_only_mark)
}

fn firmware_only_mark() -> String {
    format!("{WORDING_MARK}{MARK_SEPARATOR}{FIRMWARE_ONLY}")
}

fn withdrawn_mark() -> String {
    format!("{WORDING_MARK}{MARK_SEPARATOR}{WITHDRAWN}")
}

fn wording(packages: &Waiting, firmware: &FirmwareWaiting, urgent: &[String]) -> Option<Wording> {
    let packages_wait = *packages != Waiting::Nothing;
    if !packages_wait && firmware.is_empty() {
        return None;
    }
    Some(Wording {
        urgent: !urgent.is_empty(),
        firmware_only: !packages_wait,
    })
}

fn urgent_marks(packages: &Waiting, firmware: &FirmwareWaiting) -> Vec<String> {
    let release = match packages {
        Waiting::Urgent { release } => Some(release.clone()),
        Waiting::Nothing | Waiting::Update => None,
    };
    let firmware_releases = firmware.urgent.iter().map(|urgent| {
        format!(
            "{FIRMWARE_MARK}{MARK_SEPARATOR}{}{MARK_SEPARATOR}{}",
            urgent.device, urgent.version
        )
    });
    release.into_iter().chain(firmware_releases).collect()
}

fn withdrawn_once_nothing_waits(
    machine: &impl Machine,
    posted_file: &Path,
    packages: Option<&Waiting>,
    firmware: Option<&FirmwareWaiting>,
) -> Result<(), UpdateNoticeError> {
    let Some(posted) = posted_at(posted_file) else {
        return Ok(());
    };
    let updated_since = machine
        .last_upgrade()
        .is_some_and(|upgraded| upgraded > posted);
    let packages_done = updated_since || packages == Some(&Waiting::Nothing);
    let firmware_done = firmware.is_some_and(FirmwareWaiting::is_empty);
    if !packages_done || !firmware_done {
        return Ok(());
    }
    machine.withdraw()?;
    fs::remove_file(posted_file).map_err(remember_failed(posted_file))
}

fn withdrawn_while_its_words_are_wrong(
    machine: &impl Machine,
    posted_file: &Path,
    told: &[String],
    wording: Wording,
) -> Result<(), UpdateNoticeError> {
    let Some(posted) = posted_at(posted_file) else {
        return Ok(());
    };
    let told_firmware_only = told.contains(&firmware_only_mark());
    if !wording.firmware_only || told_firmware_only || told.contains(&withdrawn_mark()) {
        return Ok(());
    }
    machine.withdraw()?;
    let marks: Vec<String> = told.iter().cloned().chain([withdrawn_mark()]).collect();
    remembered(posted_file, posted, &marks).map_err(remember_failed(posted_file))
}

fn a_week_passed(machine: &impl Machine, posted_file: &Path, packages_wait: bool) -> bool {
    let now = machine.now();
    let a_week_ago_or_more = |last: SystemTime| {
        now.duration_since(last)
            .map_or(true, |age| age >= AT_MOST_EVERY)
    };
    posted_at(posted_file).is_none_or(a_week_ago_or_more)
        && (!packages_wait || machine.last_upgrade().is_none_or(a_week_ago_or_more))
}

fn posted_at(posted_file: &Path) -> Option<SystemTime> {
    fs::metadata(posted_file)
        .and_then(|file| file.modified())
        .ok()
}

fn marks_posted(posted_file: &Path) -> Vec<String> {
    fs::read_to_string(posted_file)
        .unwrap_or_default()
        .lines()
        .filter(|mark| !mark.is_empty())
        .map(String::from)
        .collect()
}

fn remembered(posted_file: &Path, now: SystemTime, marks: &[String]) -> io::Result<()> {
    if let Some(folder) = posted_file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut file = fs::File::create(posted_file)?;
    file.write_all(marks.join("\n").as_bytes())?;
    file.set_modified(now)
}

fn remember_failed(posted_file: &Path) -> impl Fn(io::Error) -> UpdateNoticeError {
    move |source| UpdateNoticeError::Remember {
        path: posted_file.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests;
