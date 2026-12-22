use crate::firmware::flags::HeldBack;

const CHANGED: &str = "This firmware update changed since it was shown";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Code {
    BadRequest,
    NotFound,
    Stale,
    Skipped,
    Power,
    Blocked,
    DownloadFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Refusal {
    pub(super) code: Code,
    pub(super) line: &'static str,
}

impl Code {
    #[must_use]
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Code::BadRequest => "bad_request",
            Code::NotFound => "not_found",
            Code::Stale => "stale",
            Code::Skipped => "skipped",
            Code::Power => "power",
            Code::Blocked => "blocked",
            Code::DownloadFailed => "download_failed",
        }
    }
}

impl Refusal {
    #[must_use]
    pub(super) fn blocked(line: &'static str) -> Refusal {
        Refusal {
            code: Code::Blocked,
            line,
        }
    }

    #[must_use]
    pub(super) fn stale() -> Refusal {
        Refusal {
            code: Code::Stale,
            line: CHANGED,
        }
    }

    #[must_use]
    pub(super) fn held_back(reason: HeldBack) -> Refusal {
        let code = match reason {
            HeldBack::NoCharger | HeldBack::LowBattery | HeldBack::LidShut => Code::Power,
            HeldBack::UpdatePending | HeldBack::InUse | HeldBack::Unreachable => Code::Blocked,
        };
        Refusal {
            code,
            line: reason.line(),
        }
    }
}
