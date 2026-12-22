mod clock;
mod link;
mod redaction;
mod summary;

use std::collections::BTreeSet;

use smoothie_install_proto::Failure;

use clock::clock_time;
pub use link::LINK_BUDGET;
pub use link::LINK_PREFIX;
use redaction::Redaction;
use summary::Summary;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogFacts {
    pub iso_build: String,
    pub machine: Option<String>,
    pub log: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrivateWords {
    pub users: BTreeSet<String>,
    pub full_names: BTreeSet<String>,
    pub hosts: BTreeSet<String>,
    pub wifi: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogReport {
    pub text: String,
    pub link: String,
}

impl LogReport {
    #[must_use]
    pub fn new(facts: &LogFacts, private: &PrivateWords, failure: Option<&Failure>) -> Self {
        let redaction = Redaction::new(private);
        let lines: Vec<LogLine<'_>> = log_lines(&facts.log).collect();
        let text = lines
            .iter()
            .map(|line| redaction.redact(&line.timed()))
            .collect::<Vec<_>>()
            .join("\n");
        let summary = Summary::new(facts, failure, &lines, &redaction);
        Self {
            text,
            link: summary.fitted_link(),
        }
    }
}

struct LogLine<'log> {
    seconds: Option<u64>,
    text: &'log str,
}

impl LogLine<'_> {
    fn timed(&self) -> String {
        match self.seconds {
            Some(seconds) => format!("{} {}", clock_time(seconds), self.text),
            None => self.text.to_owned(),
        }
    }
}

fn log_lines(log: &str) -> impl Iterator<Item = LogLine<'_>> {
    log.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let stamped = line
                .split_once(' ')
                .filter(|(stamp, _)| stamp.bytes().all(|byte| byte.is_ascii_digit()))
                .and_then(|(stamp, text)| Some((stamp.parse().ok()?, text)));
            match stamped {
                Some((seconds, text)) => LogLine {
                    seconds: Some(seconds),
                    text,
                },
                None => LogLine {
                    seconds: None,
                    text: line,
                },
            }
        })
}

#[cfg(test)]
mod tests;
