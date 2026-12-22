#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct DeviceFlags(u64);

impl DeviceFlags {
    pub(super) const UPDATABLE: DeviceFlags = DeviceFlags(1 << 1);
    pub(super) const SUPPORTED: DeviceFlags = DeviceFlags(1 << 5);
    pub(super) const NEEDS_REBOOT: DeviceFlags = DeviceFlags(1 << 8);
    pub(super) const NEEDS_SHUTDOWN: DeviceFlags = DeviceFlags(1 << 17);
    pub(super) const UPDATABLE_HIDDEN: DeviceFlags = DeviceFlags(1 << 37);

    #[must_use]
    pub(super) fn from_bits(bits: u64) -> DeviceFlags {
        DeviceFlags(bits)
    }

    #[must_use]
    pub(super) fn contains(self, flag: DeviceFlags) -> bool {
        self.0 & flag.0 == flag.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Problems(u64);

const SYSTEM_POWER_TOO_LOW: u64 = 1 << 0;
const UNREACHABLE: u64 = 1 << 1;
const POWER_TOO_LOW: u64 = 1 << 2;
const UPDATE_PENDING: u64 = 1 << 3;
const REQUIRE_AC_POWER: u64 = 1 << 4;
const LID_IS_CLOSED: u64 = 1 << 5;
const MISSING_LICENSE: u64 = 1 << 7;
const SYSTEM_INHIBIT: u64 = 1 << 8;
const UPDATE_IN_PROGRESS: u64 = 1 << 9;
const IN_USE: u64 = 1 << 10;
const DISPLAY_REQUIRED: u64 = 1 << 11;
const LOWER_PRIORITY: u64 = 1 << 12;
const INSECURE_PLATFORM: u64 = 1 << 13;
const FIRMWARE_LOCKED: u64 = 1 << 14;

const POWER_PROBLEMS: u64 = REQUIRE_AC_POWER | SYSTEM_POWER_TOO_LOW | LID_IS_CLOSED | POWER_TOO_LOW;
const OUT_OF_REACH: u64 =
    UPDATE_PENDING | UPDATE_IN_PROGRESS | FIRMWARE_LOCKED | INSECURE_PLATFORM | MISSING_LICENSE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeldBack {
    NoCharger,
    LowBattery,
    LidShut,
    UpdatePending,
    InUse,
    Unreachable,
}

struct ProblemLine {
    problem: u64,
    line: &'static str,
}

#[rustfmt::skip]
const PROBLEM_LINES: [ProblemLine; 13] = [
    ProblemLine { problem: REQUIRE_AC_POWER,     line: "Plug in the charger to update" },
    ProblemLine { problem: SYSTEM_POWER_TOO_LOW, line: "The battery is too low to update" },
    ProblemLine { problem: LID_IS_CLOSED,        line: "Open the lid to update" },
    ProblemLine { problem: POWER_TOO_LOW,        line: "The device's battery is too low to update" },
    ProblemLine { problem: UNREACHABLE,          line: "Connect the device to update" },
    ProblemLine { problem: DISPLAY_REQUIRED,     line: "Connect a display to update" },
    ProblemLine { problem: UPDATE_PENDING,       line: "Restart to finish the update already waiting" },
    ProblemLine { problem: UPDATE_IN_PROGRESS,   line: "An update is already being installed" },
    ProblemLine { problem: IN_USE,               line: "The device is in use" },
    ProblemLine { problem: SYSTEM_INHIBIT,       line: "Something on this computer is holding updates back" },
    ProblemLine { problem: FIRMWARE_LOCKED,      line: "The firmware is locked in this computer's setup" },
    ProblemLine { problem: INSECURE_PLATFORM,    line: "This computer's security settings don't allow the update" },
    ProblemLine { problem: MISSING_LICENSE,      line: "The device's maker hasn't allowed this update" },
];

impl Problems {
    #[must_use]
    pub(super) fn from_bits(bits: u64) -> Problems {
        Problems(bits)
    }

    #[must_use]
    pub(super) fn first_line(self) -> Option<&'static str> {
        PROBLEM_LINES
            .iter()
            .find(|known| self.0 & known.problem != 0)
            .map(|known| known.line)
    }

    #[must_use]
    pub(super) fn has_a_better_device(self) -> bool {
        self.0 & LOWER_PRIORITY != 0
    }

    #[must_use]
    pub(super) fn holds_for_power(self) -> bool {
        self.0 & POWER_PROBLEMS != 0
    }

    #[must_use]
    pub(super) fn out_of_reach(self) -> bool {
        self.0 & OUT_OF_REACH != 0
    }
}

impl HeldBack {
    #[must_use]
    pub(super) fn line(self) -> &'static str {
        let problem = match self {
            HeldBack::NoCharger => REQUIRE_AC_POWER,
            HeldBack::LowBattery => SYSTEM_POWER_TOO_LOW,
            HeldBack::LidShut => LID_IS_CLOSED,
            HeldBack::UpdatePending => UPDATE_PENDING,
            HeldBack::InUse => IN_USE,
            HeldBack::Unreachable => UNREACHABLE,
        };
        Problems(problem)
            .first_line()
            .expect("every reason Smoothie holds an update back has a line in the table")
    }
}
