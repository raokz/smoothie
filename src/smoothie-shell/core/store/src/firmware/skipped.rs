use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::io::ErrorKind;
use std::path::PathBuf;

use crate::plan::user_folder;

const FAILURES_FILE: &str = "smoothie/store/firmware-failures";
const BESIDE: &str = "part";
const FIELD_SEPARATOR: char = '\t';
const SKIPPED_AFTER_FAILURES: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct FailedRelease {
    device: String,
    version: String,
}

#[derive(Debug, Default)]
pub(super) struct Failures {
    counts: BTreeMap<FailedRelease, u32>,
}

pub(super) struct FailuresFile {
    path: PathBuf,
}

impl Failures {
    #[must_use]
    pub(super) fn parse(text: &str) -> Failures {
        let counts = text
            .lines()
            .filter_map(|line| {
                let mut fields = line.split(FIELD_SEPARATOR);
                let device = fields.next()?.to_string();
                let version = fields.next()?.to_string();
                let count = fields.next()?.parse().ok()?;
                Some((FailedRelease { device, version }, count))
            })
            .collect();
        Failures { counts }
    }

    #[must_use]
    pub(super) fn skips(&self, device: &str, version: &str) -> bool {
        let release = FailedRelease {
            device: device.to_string(),
            version: version.to_string(),
        };
        self.counts
            .get(&release)
            .is_some_and(|&count| count >= SKIPPED_AFTER_FAILURES)
    }

    fn with_failure(mut self, device: &str, version: &str) -> Failures {
        self.counts
            .retain(|release, _| release.device != device || release.version == version);
        let release = FailedRelease {
            device: device.to_string(),
            version: version.to_string(),
        };
        *self.counts.entry(release).or_default() += 1;
        self
    }

    fn without_device(mut self, device: &str) -> Option<Failures> {
        let before = self.counts.len();
        self.counts.retain(|release, _| release.device != device);
        (self.counts.len() != before).then_some(self)
    }

    fn to_text(&self) -> String {
        use std::fmt::Write;

        let mut text = String::new();
        for (release, count) in &self.counts {
            writeln!(
                text,
                "{}{FIELD_SEPARATOR}{}{FIELD_SEPARATOR}{count}",
                release.device, release.version
            )
            .expect("writing to a String never fails");
        }
        text
    }
}

impl FailuresFile {
    #[must_use]
    pub(super) fn in_state_folder() -> FailuresFile {
        FailuresFile {
            path: user_folder("XDG_STATE_HOME", ".local/state").join(FAILURES_FILE),
        }
    }

    #[must_use]
    pub(super) fn failures(&self) -> Failures {
        match fs::read_to_string(&self.path) {
            Ok(text) => Failures::parse(&text),
            Err(error) => {
                if error.kind() != ErrorKind::NotFound {
                    log::warn!("reading {}: {error}", self.path.display());
                }
                Failures::default()
            }
        }
    }

    pub(super) fn record_failure(&self, device: &str, version: &str) -> io::Result<()> {
        self.written(&self.failures().with_failure(device, version))
    }

    pub(super) fn record_success(&self, device: &str) -> io::Result<()> {
        match self.failures().without_device(device) {
            Some(left) => self.written(&left),
            None => Ok(()),
        }
    }

    fn written(&self, failures: &Failures) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let beside = self.path.with_extension(BESIDE);
        fs::write(&beside, failures.to_text())?;
        fs::rename(&beside, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    fn file(test: &str) -> FailuresFile {
        let path =
            env::temp_dir().join(format!("smoothie-store-firmware-{}-{test}", process::id()));
        fs::remove_file(&path).ok();
        FailuresFile { path }
    }

    #[test]
    fn a_release_is_skipped_after_it_failed_twice() {
        let file = file("twice");
        file.record_failure("camera", "1.2.4").unwrap();
        assert!(!file.failures().skips("camera", "1.2.4"));
        file.record_failure("camera", "1.2.4").unwrap();
        assert!(file.failures().skips("camera", "1.2.4"));
        assert!(!file.failures().skips("dock", "1.2.4"));
        fs::remove_file(&file.path).ok();
    }

    #[test]
    fn a_newer_release_is_not_skipped() {
        let file = file("newer");
        file.record_failure("camera", "1.2.4").unwrap();
        file.record_failure("camera", "1.2.4").unwrap();
        assert!(!file.failures().skips("camera", "1.2.5"));
        file.record_failure("camera", "1.2.5").unwrap();
        let failures = file.failures();
        assert!(!failures.skips("camera", "1.2.4"));
        assert!(!failures.skips("camera", "1.2.5"));
        fs::remove_file(&file.path).ok();
    }

    #[test]
    fn a_release_that_installed_is_no_longer_skipped() {
        let file = file("installed");
        file.record_failure("camera", "1.2.4").unwrap();
        file.record_failure("camera", "1.2.4").unwrap();
        file.record_failure("dock", "2.0").unwrap();
        file.record_success("camera").unwrap();
        let failures = file.failures();
        assert!(!failures.skips("camera", "1.2.4"));
        assert_eq!(failures.counts.len(), 1);
        fs::remove_file(&file.path).ok();
    }

    #[test]
    fn a_success_with_nothing_recorded_writes_no_file() {
        let file = file("nothing");
        file.record_success("camera").unwrap();
        assert!(!file.path.exists());
    }

    #[test]
    fn no_file_skips_nothing() {
        assert!(!file("none").failures().skips("camera", "1.2.4"));
    }

    #[test]
    fn broken_lines_are_ignored() {
        let failures = Failures::parse("camera\t1.2.4\n\ndock\t2.0\ttwo\nkeyboard\t3.0\t2\n");
        assert!(!failures.skips("camera", "1.2.4"));
        assert!(failures.skips("keyboard", "3.0"));
    }
}
