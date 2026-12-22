use std::time::SystemTime;

use serde_json::Value;

use crate::firmware::device::Restart;
use crate::firmware::install::code::Code;
use crate::firmware::install::code::Refusal;
use crate::firmware::naming;
use crate::firmware::release::Release;
use crate::firmware::shown::Firmware;
use crate::firmware::shown::Offered;
use crate::job::Progress;

pub(super) const MOST_BYTES: u64 = 256 * 1024 * 1024;
const SIZE_SLACK_BYTES: u64 = 1024 * 1024;
const HTTPS: &str = "https://";
const NEEDS_DEVICE_AND_VERSION: &str = "A firmware update needs a device and a version";
const NOT_OFFERED: &str = "This firmware update is no longer offered";
const SKIPPED: &str = "This firmware update is skipped, so only Install Anyway installs it";
const NO_SIZE: &str = "This firmware update doesn't say how large it is";
const TOO_LARGE: &str = "This firmware update is too large to download";
const NO_CHECKSUM: &str = "This firmware update has no checksum to check its download against";
const NO_SECURE_ADDRESS: &str = "This firmware update has no secure download address";

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct InstallRefused {
    pub(crate) code: &'static str,
    pub(crate) msg: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InstallTarget {
    pub(super) device_id: String,
    pub(super) title: String,
    pub(super) version: String,
    pub(super) size: u64,
    pub(super) locations: Vec<String>,
    pub(super) sha256: String,
    pub(super) file_name: String,
    pub(super) remote_id: String,
    pub(super) restart: Restart,
    pub(super) list_checked: Option<SystemTime>,
}

struct Asked<'args> {
    device: &'args str,
    version: &'args str,
    anyway: bool,
}

impl InstallTarget {
    pub(crate) fn asked(
        args: &Value,
        firmware: Option<&Firmware>,
    ) -> Result<InstallTarget, InstallRefused> {
        let asked = Asked::from_args(args)
            .ok_or_else(|| refused(Code::BadRequest, NEEDS_DEVICE_AND_VERSION))?;
        let Some(firmware) = firmware else {
            return Err(refused(Code::NotFound, NOT_OFFERED));
        };
        let offered = firmware
            .offered
            .iter()
            .find(|offered| offered.update.device.id == asked.device)
            .ok_or_else(|| refused(Code::NotFound, NOT_OFFERED))?;
        asked.allowed(offered)?;
        InstallTarget::of(offered, firmware.checked)
    }

    fn of(
        offered: &Offered,
        list_checked: Option<SystemTime>,
    ) -> Result<InstallTarget, InstallRefused> {
        let device = &offered.update.device;
        let release = &offered.update.release;
        if release.size == 0 {
            return Err(refused(Code::Blocked, NO_SIZE));
        }
        if release.size > MOST_BYTES {
            return Err(refused(Code::Blocked, TOO_LARGE));
        }
        let Some(sha256) = release.sha256.clone() else {
            return Err(refused(Code::Blocked, NO_CHECKSUM));
        };
        let locations: Vec<String> = release
            .locations
            .iter()
            .filter(|location| location.starts_with(HTTPS))
            .cloned()
            .collect();
        if locations.is_empty() {
            return Err(refused(Code::Blocked, NO_SECURE_ADDRESS));
        }
        Ok(InstallTarget {
            device_id: device.id.clone(),
            title: naming::plain_name(device),
            version: release.version.clone(),
            size: release.size,
            locations,
            sha256,
            file_name: release.filename.clone(),
            remote_id: release.remote_id.clone(),
            restart: device.restart(),
            list_checked,
        })
    }

    #[must_use]
    pub(super) fn most_bytes(&self) -> u64 {
        self.size.saturating_add(SIZE_SLACK_BYTES).min(MOST_BYTES)
    }

    #[must_use]
    pub(crate) fn progress(&self, job: String) -> Progress {
        Progress::for_firmware(job, &self.title, &self.device_id, self.size)
    }

    #[must_use]
    pub(super) fn is_offered_as(&self, release: &Release) -> bool {
        release.version == self.version && release.sha256.as_deref() == Some(self.sha256.as_str())
    }

    #[must_use]
    pub(super) fn restart_word(&self) -> Option<&'static str> {
        match self.restart {
            Restart::None => None,
            Restart::ToFinish | Restart::Shutdown => Some(self.restart.as_str()),
        }
    }
}

impl<'args> Asked<'args> {
    fn from_args(args: &'args Value) -> Option<Asked<'args>> {
        let text = |field: &str| {
            args.get(field)
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
        };
        Some(Asked {
            device: text("device")?,
            version: text("version")?,
            anyway: args
                .get("anyway")
                .and_then(Value::as_bool)
                .unwrap_or_default(),
        })
    }

    fn allowed(&self, offered: &Offered) -> Result<(), InstallRefused> {
        let device = &offered.update.device;
        if offered.update.release.version != self.version {
            return Err(Refusal::stale().into());
        }
        if let Some(line) = device.unavailable() {
            let code = if device.problems.holds_for_power() {
                Code::Power
            } else {
                Code::Blocked
            };
            return Err(refused(code, line));
        }
        if offered.skipped && !self.anyway {
            return Err(refused(Code::Skipped, SKIPPED));
        }
        Ok(())
    }
}

impl From<Refusal> for InstallRefused {
    fn from(refusal: Refusal) -> InstallRefused {
        refused(refusal.code, refusal.line)
    }
}

fn refused(code: Code, line: &str) -> InstallRefused {
    InstallRefused {
        code: code.as_str(),
        msg: line.to_string(),
    }
}
