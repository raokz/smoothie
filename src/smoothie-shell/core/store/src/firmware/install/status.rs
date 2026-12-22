#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FwupdStatus {
    Unknown,
    Idle,
    Loading,
    Decompressing,
    DeviceRestart,
    DeviceWrite,
    DeviceVerify,
    Scheduling,
    Downloading,
    DeviceRead,
    DeviceErase,
    WaitingForAuth,
    DeviceBusy,
    Shutdown,
    WaitingForUser,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Heard {
    Status(FwupdStatus),
    Percentage(u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct InstallPhase {
    asked_for_password: bool,
    installing: bool,
    touched_the_device: bool,
}

impl From<u32> for FwupdStatus {
    fn from(told: u32) -> FwupdStatus {
        match told {
            1 => FwupdStatus::Idle,
            2 => FwupdStatus::Loading,
            3 => FwupdStatus::Decompressing,
            4 => FwupdStatus::DeviceRestart,
            5 => FwupdStatus::DeviceWrite,
            6 => FwupdStatus::DeviceVerify,
            7 => FwupdStatus::Scheduling,
            8 => FwupdStatus::Downloading,
            9 => FwupdStatus::DeviceRead,
            10 => FwupdStatus::DeviceErase,
            11 => FwupdStatus::WaitingForAuth,
            12 => FwupdStatus::DeviceBusy,
            13 => FwupdStatus::Shutdown,
            14 => FwupdStatus::WaitingForUser,
            _ => FwupdStatus::Unknown,
        }
    }
}

impl FwupdStatus {
    #[must_use]
    fn touches_the_device(self) -> bool {
        matches!(
            self,
            FwupdStatus::DeviceRestart
                | FwupdStatus::DeviceWrite
                | FwupdStatus::DeviceVerify
                | FwupdStatus::DeviceErase
        )
    }
}

impl InstallPhase {
    pub(super) fn heard(&mut self, heard: Heard) {
        match heard {
            Heard::Status(FwupdStatus::WaitingForAuth) => self.asked_for_password = true,
            Heard::Status(FwupdStatus::Unknown | FwupdStatus::Idle) => {}
            Heard::Status(status) => {
                self.installing |= self.asked_for_password || status.touches_the_device();
                self.touched_the_device |= status.touches_the_device();
            }
            Heard::Percentage(_) => self.installing |= self.asked_for_password,
        }
    }

    #[must_use]
    pub(super) fn is_installing(self) -> bool {
        self.installing
    }

    #[must_use]
    pub(super) fn touched_the_device(self) -> bool {
        self.touched_the_device
    }
}
