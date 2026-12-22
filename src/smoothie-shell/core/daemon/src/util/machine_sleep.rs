use std::process::Command;

use super::spawn_detached;

const SLEEP_PROGRAM: &str = "smoothie-sleep";

pub fn machine_sleeps(who: &str) {
    if let Err(error) = spawn_detached(Command::new(SLEEP_PROGRAM)) {
        log::warn!("{who}: starting {SLEEP_PROGRAM}: {error}");
    }
}
