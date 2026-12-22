use std::time::Duration;

use tokio::time::Instant;

const QUIET_FOR: Duration = Duration::from_millis(500);
const AT_MOST: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Settling {
    since: Instant,
    pub(super) until: Instant,
}

impl Settling {
    #[must_use]
    pub(super) fn after_change(settling: Option<Settling>, now: Instant) -> Settling {
        let since = settling.map_or(now, |settling| settling.since);
        Settling {
            since,
            until: (now + QUIET_FOR).min(since + AT_MOST),
        }
    }
}
