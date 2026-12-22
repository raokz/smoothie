use std::path::PathBuf;

use crate::util::xdg;

pub(super) const TIMERS_FILE: &str = "timers.json";

pub(super) fn config_path() -> PathBuf {
    xdg::config().join("smoothie/calendars")
}

pub(super) fn cache_dir() -> PathBuf {
    xdg::user_cache().join("smoothie/calendars")
}

pub(super) fn timers_path() -> PathBuf {
    xdg::state().join("smoothie").join(TIMERS_FILE)
}
