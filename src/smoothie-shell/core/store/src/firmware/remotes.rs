use std::time::Duration;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use crate::firmware::fields::Fields;

const LVFS: &str = "lvfs";
const NEVER_DOWNLOADED: u64 = u64::MAX;

#[must_use]
pub(super) fn lvfs_checked(remotes: &[Fields]) -> Option<SystemTime> {
    let lvfs = remotes
        .iter()
        .find(|remote| remote.text("RemoteId") == Some(LVFS))?;
    if !lvfs.is_true("Enabled") {
        return None;
    }
    let seconds = lvfs
        .number("ModificationTime")
        .filter(|&seconds| seconds != NEVER_DOWNLOADED)?;
    UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}
