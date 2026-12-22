use crate::firmware::flags::HeldBack;
use crate::firmware::install::code::Code;
use crate::firmware::install::code::Refusal;
use crate::firmware::install::status::InstallPhase;
use crate::job::Progress;

const FWUPD_ERROR: &str = "org.freedesktop.fwupd.";
const SIGNED_LOADER_SUFFIX: &str = ".efi.signed";
const DAEMON_STOPPED: &str = "daemon was stopped";

const DOWNLOAD_FAILED: &str = "Couldn't download the firmware update.";
const DOWNLOAD_DIFFERS: &str = "The download didn't match the firmware update its maker published.";
const DEVICE_GONE: &str = "The device isn't connected.";
const NO_SIGNED_LOADER: &str = "The firmware updater isn't signed for Secure Boot yet.";
const NEEDS_USER_ACTION: &str =
    "This device needs a step done on the device itself, which the Store can't show yet.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ending {
    Refused(Refusal),
    PasswordRefused,
    DownloadFailed,
    DownloadDiffers,
    FwupdUnreachable,
    ReleaseFailed { touched_the_device: bool },
    InstallFailed { touched_the_device: bool },
    InstallCutOff { touched_the_device: bool },
    NeedsUserAction { maybe_changed: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FwupdError {
    PasswordNotGiven,
    DeviceGone,
    NoSignedLoader,
    VersionTaken,
    NeedsUserAction,
    HeldBack(HeldBack),
    BrokenSystem,
    DaemonStopped,
    ReleaseBroken,
    Other,
}

impl FwupdError {
    fn named(name: &str, message: Option<&str>) -> FwupdError {
        match name {
            "AuthFailed" | "PermissionDenied" | "AuthExpired" => FwupdError::PasswordNotGiven,
            "NotFound" if message.is_some_and(|text| text.contains(SIGNED_LOADER_SUFFIX)) => {
                FwupdError::NoSignedLoader
            }
            "NotFound" => FwupdError::DeviceGone,
            "VersionSame" | "VersionNewer" | "NothingToDo" => FwupdError::VersionTaken,
            "NeedsUserAction" => FwupdError::NeedsUserAction,
            "AcPowerRequired" => FwupdError::HeldBack(HeldBack::NoCharger),
            "BatteryLevelTooLow" => FwupdError::HeldBack(HeldBack::LowBattery),
            "AlreadyPending" => FwupdError::HeldBack(HeldBack::UpdatePending),
            "Busy" => FwupdError::HeldBack(HeldBack::InUse),
            "NotReachable" => FwupdError::HeldBack(HeldBack::Unreachable),
            "BrokenSystem" => FwupdError::BrokenSystem,
            "Internal" if message.is_some_and(|text| text.contains(DAEMON_STOPPED)) => {
                FwupdError::DaemonStopped
            }
            "InvalidFile" | "InvalidData" | "SignatureInvalid" | "Read" | "Write" => {
                FwupdError::ReleaseBroken
            }
            _ => FwupdError::Other,
        }
    }

    fn is_about_the_release(self, phase: InstallPhase) -> bool {
        match self {
            FwupdError::ReleaseBroken => true,
            FwupdError::Other => phase.is_installing(),
            FwupdError::PasswordNotGiven
            | FwupdError::DeviceGone
            | FwupdError::NoSignedLoader
            | FwupdError::VersionTaken
            | FwupdError::NeedsUserAction
            | FwupdError::HeldBack(_)
            | FwupdError::BrokenSystem
            | FwupdError::DaemonStopped => false,
        }
    }

    fn ending_before_writing(self, phase: InstallPhase) -> Ending {
        let failed = Ending::InstallFailed {
            touched_the_device: false,
        };
        match self {
            FwupdError::PasswordNotGiven => Ending::PasswordRefused,
            FwupdError::DeviceGone => Ending::Refused(Refusal::blocked(DEVICE_GONE)),
            FwupdError::NoSignedLoader => Ending::Refused(Refusal::blocked(NO_SIGNED_LOADER)),
            FwupdError::VersionTaken => Ending::Refused(Refusal::stale()),
            FwupdError::NeedsUserAction => Ending::NeedsUserAction {
                maybe_changed: phase.is_installing(),
            },
            FwupdError::HeldBack(reason) => Ending::Refused(Refusal::held_back(reason)),
            FwupdError::DaemonStopped => Ending::InstallCutOff {
                touched_the_device: false,
            },
            FwupdError::ReleaseBroken | FwupdError::Other if self.is_about_the_release(phase) => {
                Ending::ReleaseFailed {
                    touched_the_device: false,
                }
            }
            FwupdError::ReleaseBroken | FwupdError::Other | FwupdError::BrokenSystem => failed,
        }
    }
}

impl Ending {
    #[must_use]
    pub(super) fn of_install_error(error: &zbus::Error, phase: InstallPhase) -> Ending {
        let touched_the_device = phase.touched_the_device();
        let zbus::Error::MethodError(name, message, _) = error else {
            return Ending::InstallCutOff { touched_the_device };
        };
        let Some(fwupd_error) = name.as_str().strip_prefix(FWUPD_ERROR) else {
            return Ending::InstallCutOff { touched_the_device };
        };
        let told = FwupdError::named(fwupd_error, message.as_deref());
        if !touched_the_device {
            return told.ending_before_writing(phase);
        }
        match told {
            FwupdError::DaemonStopped => Ending::InstallCutOff { touched_the_device },
            FwupdError::NeedsUserAction => Ending::NeedsUserAction {
                maybe_changed: true,
            },
            _ if told.is_about_the_release(phase) => Ending::ReleaseFailed { touched_the_device },
            _ => Ending::InstallFailed { touched_the_device },
        }
    }

    #[must_use]
    pub(super) fn counts_against_the_release(self) -> bool {
        matches!(self, Ending::ReleaseFailed { .. })
    }

    pub(super) fn applied_to(self, progress: &mut Progress) {
        let download_failed = Code::DownloadFailed.as_str();
        match self {
            Ending::Refused(refusal) => {
                progress.failed_with(refusal.code.as_str(), refusal.line.to_string(), true);
            }
            Ending::PasswordRefused => progress.firmware_password_refused(),
            Ending::NeedsUserAction { maybe_changed } => {
                progress.failed_with(
                    Code::Blocked.as_str(),
                    NEEDS_USER_ACTION.to_string(),
                    !maybe_changed,
                );
            }
            Ending::DownloadFailed => {
                progress.failed_leaving_the_device(download_failed, DOWNLOAD_FAILED);
            }
            Ending::DownloadDiffers => {
                progress.failed_leaving_the_device(download_failed, DOWNLOAD_DIFFERS);
            }
            Ending::FwupdUnreachable
            | Ending::ReleaseFailed {
                touched_the_device: false,
            }
            | Ending::InstallFailed {
                touched_the_device: false,
            }
            | Ending::InstallCutOff {
                touched_the_device: false,
            } => progress.firmware_didnt_install(),
            Ending::ReleaseFailed {
                touched_the_device: true,
            }
            | Ending::InstallFailed {
                touched_the_device: true,
            }
            | Ending::InstallCutOff {
                touched_the_device: true,
            } => progress.firmware_didnt_finish(),
        }
    }
}
