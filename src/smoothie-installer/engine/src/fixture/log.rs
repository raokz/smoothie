use std::fmt::Write;

use smoothie_install_proto::Step;

use super::FixtureSteps;
use crate::live::finished_line;
use crate::live::started_line;
use crate::log_report::LogFacts;

const FIXTURE_BUILD: &str = "fixture";
const FIXTURE_MACHINE: &str = "Fixture Laptop 14";
const FIXTURE_START_SECONDS: u64 = 1_766_066_705;
const SECONDS_PER_LINE: u64 = 7;

impl FixtureSteps {
    pub(super) fn fixture_log_facts(&self) -> LogFacts {
        let mut lines = vec![format!("the engine starts on ISO build {FIXTURE_BUILD}")];
        if let Some(fail) = &self.fail {
            let failed = fail.step();
            for step in Step::ALL.into_iter().take_while(|step| *step != failed) {
                lines.push(started_line(step));
                lines.push(finished_line(step, None));
            }
            lines.push(started_line(failed));
            lines.push(finished_line(failed, Some(&fail.error())));
        }
        let log = (0..)
            .zip(lines)
            .fold(String::new(), |mut log, (index, line)| {
                let seconds = FIXTURE_START_SECONDS + index * SECONDS_PER_LINE;
                writeln!(log, "{seconds} {line}").expect("writing to a String never fails");
                log
            });
        LogFacts {
            iso_build: FIXTURE_BUILD.to_owned(),
            machine: Some(FIXTURE_MACHINE.to_owned()),
            log,
        }
    }
}
