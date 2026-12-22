use super::AUTH_REFUSED;
use super::Changes;
use super::Failure;
use super::Heading;
use super::Progress;
use super::Stage;

pub(crate) const FIRMWARE_KIND: &str = "firmware";
const FIRMWARE_FAILED: &str = "firmware_failed";
const NOTHING_CHANGED: &str = "Nothing was changed on your device.";
const DIDNT_INSTALL: &str = "The firmware update didn't install.";
const DIDNT_FINISH: &str = "The firmware update didn't finish. Keep the computer plugged in and \
                            try again. Don't turn it off while it updates.";
const PASSWORD_REFUSED: &str = "The update wasn't allowed: the password wasn't given.";

#[derive(Default)]
pub(super) struct FirmwareSide {
    pub(super) percent: Option<u32>,
    pub(super) cancel_closed: bool,
    pub(super) finish_restart: Option<&'static str>,
}

impl Progress {
    #[must_use]
    pub(crate) fn for_firmware(id: String, title: &str, device: &str, download: u64) -> Progress {
        let heading = Heading {
            kind: FIRMWARE_KIND.to_string(),
            title: title.to_string(),
            apps: vec![device.to_string()],
            restart: false,
            bytes_total: download,
        };
        Progress::from_heading(id, heading, Changes::Firmware, Stage::Plan)
    }

    pub(crate) fn bytes_arrived(&mut self, bytes: u64) {
        self.bytes_done = bytes;
        self.bytes_total = self.bytes_total.max(bytes);
    }

    pub(crate) fn percent_done(&mut self, percent: u32) {
        self.firmware.percent = Some(percent);
    }

    pub(crate) fn close_cancel(&mut self) {
        self.firmware.cancel_closed = true;
    }

    pub(crate) fn done_needing(&mut self, restart: Option<&'static str>) {
        self.firmware.finish_restart = restart;
        self.ended(Stage::Done, false, None);
    }

    pub(crate) fn failed_with(&mut self, code: &str, msg: String, unchanged: bool) {
        let failure = Failure {
            code: code.to_string(),
            msg,
            unchanged,
        };
        self.ended(Stage::Failed, unchanged, Some(failure));
    }

    pub(crate) fn failed_leaving_the_device(&mut self, code: &str, reason: &str) {
        self.failed_with(code, format!("{reason} {NOTHING_CHANGED}"), true);
    }

    pub(crate) fn firmware_didnt_install(&mut self) {
        self.failed_leaving_the_device(FIRMWARE_FAILED, DIDNT_INSTALL);
    }

    pub(crate) fn firmware_didnt_finish(&mut self) {
        self.failed_with(FIRMWARE_FAILED, DIDNT_FINISH.to_string(), false);
    }

    pub(crate) fn firmware_password_refused(&mut self) {
        let failure = Failure {
            code: AUTH_REFUSED.to_string(),
            msg: format!("{PASSWORD_REFUSED} {NOTHING_CHANGED}"),
            unchanged: true,
        };
        self.ended(Stage::Canceled, true, Some(failure));
    }

    pub(crate) fn failed_not_set_up(&mut self) {
        self.failed_before_helper(Failure::not_set_up());
    }

    pub(super) fn firmware_ended_unexpectedly(&mut self) {
        if self.end.is_some() {
            return;
        }
        if self.firmware.cancel_closed {
            self.firmware_didnt_finish();
        } else {
            self.firmware_didnt_install();
        }
    }
}
