use std::fs::File;
use std::io;
use std::io::Read;
use std::io::Seek;
use std::io::SeekFrom;

use jiff::Timestamp;

const LOG_TIME: &str = "%Y-%m-%dT%H:%M:%S%z";
const TAIL_BYTES: u64 = 1024 * 1024;
const COMMAND_STARTED: &str = "[PACMAN] Running ";
const UPGRADE_STARTED: &str = "[PACMAN] starting full system upgrade";
const COMPLETED: &str = "[ALPM] transaction completed";

#[must_use]
pub(crate) fn last_full_upgrade() -> Option<Timestamp> {
    let tail = log_tail()
        .inspect_err(|error| log::info!("reading pacman's log: {error}"))
        .ok()?;
    last_full_upgrade_in(&tail)
}

fn log_tail() -> io::Result<String> {
    let mut log = File::open(smoothie_pacman::log_file()?)?;
    let length = log.metadata()?.len();
    log.seek(SeekFrom::Start(length.saturating_sub(TAIL_BYTES)))?;
    let mut bytes = Vec::new();
    log.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn last_full_upgrade_in(log: &str) -> Option<Timestamp> {
    let mut upgrading = false;
    let mut last = None;
    for line in log.lines() {
        if line.contains(COMMAND_STARTED) {
            upgrading = false;
        } else if line.ends_with(UPGRADE_STARTED) {
            upgrading = true;
        } else if upgrading && line.ends_with(COMPLETED) {
            upgrading = false;
            last = Some(line);
        }
    }
    let (time, _) = last?.strip_prefix('[')?.split_once(']')?;
    Timestamp::strptime(LOG_TIME, time).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_full_upgrade_is_the_last_one_that_completed() {
        let log = concat!(
            "[2026-11-20T10:00:00+0530] [PACMAN] Running 'pacman -Syu'\n",
            "[2026-11-20T10:00:01+0530] [PACMAN] starting full system upgrade\n",
            "[2026-11-20T10:05:00+0530] [ALPM] transaction completed\n",
            "[2026-12-01T10:00:00+0530] [PACMAN] Running 'pacman -Syu'\n",
            "[2026-12-01T10:00:01+0530] [PACMAN] starting full system upgrade\n",
            "[2026-12-01T10:05:00+0530] [ALPM] transaction completed\n",
            "[2026-12-05T10:00:00+0530] [PACMAN] Running 'pacman -Swu --noconfirm'\n",
            "[2026-12-05T10:00:01+0530] [PACMAN] starting full system upgrade\n",
            "[2026-12-06T10:00:00+0530] [PACMAN] Running 'pacman -S firefox'\n",
            "[2026-12-06T10:01:00+0530] [ALPM] transaction completed\n",
        );
        let completed: Timestamp = "2026-12-01T04:35:00Z".parse().unwrap();
        assert_eq!(last_full_upgrade_in(log), Some(completed));
        assert_eq!(last_full_upgrade_in("[ALPM] nothing here\n"), None);
    }
}
