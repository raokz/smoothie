#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CheckExit {
    Success,
    Failure,
}

impl CheckExit {
    #[must_use]
    pub(crate) fn level(self) -> log::Level {
        match self {
            CheckExit::Success => log::Level::Info,
            CheckExit::Failure => log::Level::Error,
        }
    }
}
