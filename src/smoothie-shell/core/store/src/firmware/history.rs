use std::time::Duration;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use crate::firmware::device::Device;
use crate::firmware::fields::Fields;
use crate::firmware::naming;

const SUCCESS: u64 = 2;
const FAILED: u64 = 3;
const FAILED_TRANSIENT: u64 = 5;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct LastResult {
    pub(super) device: String,
    pub(super) name: String,
    pub(super) ok: bool,
    pub(super) at: SystemTime,
}

#[must_use]
pub(super) fn last_result(history: &[Fields]) -> Option<LastResult> {
    history
        .iter()
        .filter_map(ended_update)
        .max_by_key(|result| result.at)
}

fn ended_update(entry: &Fields) -> Option<LastResult> {
    let ok = match entry.number("UpdateState")? {
        SUCCESS => true,
        FAILED | FAILED_TRANSIENT => false,
        _ => return None,
    };
    let device = Device::from_fields(entry).filter(Device::finishes_while_starting)?;
    let at = UNIX_EPOCH.checked_add(Duration::from_secs(entry.number("Modified")?))?;
    Some(LastResult {
        name: naming::plain_name(&device),
        device: device.id,
        ok,
        at,
    })
}
