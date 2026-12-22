use std::fs;
use std::io;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process;

use serde_json::Value;
use serde_json::json;

use crate::firmware::machine;
use crate::firmware::shown::Offered;
use crate::firmware::watch;
use crate::plan::user_folder;

const WAITING_FILE: &str = "smoothie/store/firmware-waiting";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UrgentRelease {
    pub(crate) device: String,
    pub(crate) version: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FirmwareWaiting {
    pub(crate) count: usize,
    pub(crate) bytes: u64,
    pub(crate) restart: bool,
    pub(crate) urgent: Vec<UrgentRelease>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct WaitingRecord {
    count: usize,
}

struct WaitingFile {
    path: PathBuf,
}

impl FirmwareWaiting {
    #[must_use]
    pub(super) fn of(offered: &[Offered]) -> FirmwareWaiting {
        let waiting: Vec<_> = offered
            .iter()
            .filter(|offered| !offered.skipped && !offered.update.device.is_out_of_reach())
            .map(|offered| &offered.update)
            .collect();
        let urgent = waiting
            .iter()
            .filter(|update| update.release.is_urgent())
            .map(|update| UrgentRelease {
                device: update.device.id.clone(),
                version: update.release.version.clone(),
            })
            .collect();
        FirmwareWaiting {
            count: waiting.len(),
            bytes: waiting.iter().map(|update| update.release.size).sum(),
            restart: waiting
                .iter()
                .any(|update| update.device.finishes_while_starting()),
            urgent,
        }
    }

    #[must_use]
    pub(crate) fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn record(&self) -> WaitingRecord {
        WaitingRecord { count: self.count }
    }

    pub(super) fn record_in_state_folder(&self) {
        let file = WaitingFile::in_state_folder();
        if let Err(error) = file.write(self.record()) {
            log::warn!("writing {}: {error}", file.path.display());
        }
    }
}

impl WaitingRecord {
    #[must_use]
    fn parse(text: &str) -> Option<WaitingRecord> {
        let told: Value = serde_json::from_str(text).ok()?;
        Some(WaitingRecord {
            count: usize::try_from(told.get("count")?.as_u64()?).ok()?,
        })
    }

    fn to_text(self) -> String {
        json!({ "count": self.count }).to_string()
    }
}

impl WaitingFile {
    fn in_state_folder() -> WaitingFile {
        WaitingFile {
            path: user_folder("XDG_STATE_HOME", ".local/state").join(WAITING_FILE),
        }
    }

    fn written(&self) -> Option<WaitingRecord> {
        match fs::read_to_string(&self.path) {
            Ok(text) => WaitingRecord::parse(&text),
            Err(error) => {
                if error.kind() != ErrorKind::NotFound {
                    log::warn!("reading {}: {error}", self.path.display());
                }
                None
            }
        }
    }

    fn write(&self, record: WaitingRecord) -> io::Result<()> {
        if self.written() == Some(record) {
            return Ok(());
        }
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let beside = self.path.with_extension(format!("part-{}", process::id()));
        let written =
            fs::write(&beside, record.to_text()).and_then(|()| fs::rename(&beside, &self.path));
        if written.is_err() {
            fs::remove_file(&beside).ok();
        }
        written
    }
}

#[must_use]
pub(crate) fn read_and_recorded() -> Option<FirmwareWaiting> {
    if machine::is_live_session() {
        return Some(FirmwareWaiting::default());
    }
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            log::warn!("firmware updates aren't asked for: {error}");
            return None;
        }
    };
    let firmware = runtime.block_on(watch::firmware_now())?;
    let waiting = firmware.waiting();
    waiting.record_in_state_folder();
    Some(waiting)
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;
    use std::time::Duration;

    use super::*;

    fn file(test: &str) -> WaitingFile {
        let path = env::temp_dir().join(format!(
            "smoothie-store-firmware-waiting-{}-{test}",
            process::id()
        ));
        fs::remove_file(&path).ok();
        WaitingFile { path }
    }

    #[test]
    fn the_waiting_count_is_read_back_as_written() {
        let file = file("round-trip");
        assert_eq!(file.written(), None);
        let two = WaitingRecord { count: 2 };
        file.write(two).unwrap();
        assert_eq!(file.written(), Some(two));
        file.write(WaitingRecord::default()).unwrap();
        assert_eq!(file.written(), Some(WaitingRecord::default()));
        let part = file.path.with_extension(format!("part-{}", process::id()));
        assert!(!part.exists());
        fs::remove_file(&file.path).ok();
    }

    #[test]
    fn the_file_holds_the_count_core_reads() {
        let record = WaitingRecord { count: 3 };
        let told: Value = serde_json::from_str(&record.to_text()).unwrap();
        assert_eq!(told, json!({"count": 3}));
    }

    #[test]
    fn an_unchanged_count_is_not_written_again() {
        let file = file("unchanged");
        let record = WaitingRecord { count: 1 };
        file.write(record).unwrap();
        let first = fs::metadata(&file.path).unwrap().modified().unwrap();
        let earlier = first - Duration::from_mins(1);
        fs::File::options()
            .write(true)
            .open(&file.path)
            .unwrap()
            .set_modified(earlier)
            .unwrap();
        file.write(record).unwrap();
        let after = fs::metadata(&file.path).unwrap().modified().unwrap();
        assert_eq!(after, earlier);
        fs::remove_file(&file.path).ok();
    }

    #[test]
    fn a_file_that_does_not_read_is_no_record() {
        assert_eq!(WaitingRecord::parse("3"), None);
        assert_eq!(WaitingRecord::parse("{\"count\": -1}"), None);
        assert_eq!(WaitingRecord::parse(""), None);
    }
}
