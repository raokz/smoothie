use std::fmt::Write as _;

use smoothie_install_proto::Failure;

use super::LogFacts;
use super::LogLine;
use super::link::fits;
use super::link::link_to;
use super::redaction::Redaction;
use crate::wire_name::wire_name;

const TITLE: &str = "Smoothie install report";
const LOG_MARK: &str = "--- log";
const STDERR_INDENT: &str = "  ";
const LINE_CHARS: usize = 160;
const CUT_MARK: char = '…';
const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

pub(super) struct Summary {
    header: Vec<String>,
    stderr: Vec<String>,
    log: Vec<String>,
}

impl Summary {
    pub(super) fn new(
        facts: &LogFacts,
        failure: Option<&Failure>,
        lines: &[LogLine<'_>],
        redaction: &Redaction,
    ) -> Self {
        let mut header = vec![format!(
            "version: {} (engine {ENGINE_VERSION})",
            facts.iso_build
        )];
        header.extend(facts.machine.iter().map(|name| format!("machine: {name}")));
        let detail = failure.and_then(|failure| failure.detail.as_ref());
        header.extend(failure.map(failed_line));
        header.extend(detail.and_then(|detail| {
            let tool = detail.tool.as_ref()?;
            Some(match detail.exit_code {
                Some(code) => format!("tool: {tool} exited {code}"),
                None => format!("tool: {tool}"),
            })
        }));
        let stderr = detail
            .map(|detail| detail.stderr_tail.as_slice())
            .unwrap_or_default()
            .iter()
            .map(|line| format!("{STDERR_INDENT}{line}"));
        let log = lines.iter().map(|line| line.text.to_owned());
        let shown = |line: String| cut(&redaction.redact(&line));
        Self {
            header: header.into_iter().map(shown).collect(),
            stderr: stderr.map(shown).collect(),
            log: log.map(shown).collect(),
        }
    }

    pub(super) fn fitted_link(&self) -> String {
        let all_stderr = self.stderr.len();
        let newest = usize::from(!self.log.is_empty());
        most_that_fit(self.log.len(), |kept| self.link_within(all_stderr, kept))
            .or_else(|| most_that_fit(all_stderr, |kept| self.link_within(kept, newest)))
            .or_else(|| self.link_within(0, newest))
            .or_else(|| self.link_within(0, 0))
            .unwrap_or_else(|| cut_to_fit(&self.text(0, 0)))
    }

    fn text(&self, stderr_kept: usize, log_kept: usize) -> String {
        let stderr = &self.stderr[self.stderr.len() - stderr_kept..];
        let log = &self.log[self.log.len() - log_kept..];
        let mut text = String::from(TITLE);
        for line in self.header.iter().chain(stderr) {
            write!(text, "\n{line}").expect("writing to a String never fails");
        }
        write!(text, "\n{LOG_MARK}").expect("writing to a String never fails");
        for line in log {
            write!(text, "\n{line}").expect("writing to a String never fails");
        }
        text
    }

    fn link_within(&self, stderr_kept: usize, log_kept: usize) -> Option<String> {
        let link = link_to(&self.text(stderr_kept, log_kept));
        fits(&link).then_some(link)
    }
}

fn cut_to_fit(text: &str) -> String {
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let link_of = |chars: usize| {
        let end = ends.get(chars).copied().unwrap_or(text.len());
        let link = link_to(&text[..end]);
        fits(&link).then_some(link)
    };
    most_that_fit(ends.len(), link_of).unwrap_or_else(|| link_to(""))
}

fn most_that_fit(count: usize, link_of: impl Fn(usize) -> Option<String>) -> Option<String> {
    if count == 0 {
        return None;
    }
    let mut best = link_of(1)?;
    let (mut low, mut high) = (2, count);
    while low <= high {
        let middle = low + (high - low) / 2;
        match link_of(middle) {
            Some(link) => {
                best = link;
                low = middle + 1;
            }
            None => high = middle - 1,
        }
    }
    Some(best)
}

fn failed_line(failure: &Failure) -> String {
    let mut line = String::from("failed:");
    if let Some(step) = &failure.step {
        write!(line, " {}", wire_name(step)).expect("writing to a String never fails");
    }
    write!(line, " {}", wire_name(&failure.code)).expect("writing to a String never fails");
    if let Some(detail) = &failure.detail {
        if let Some(reason) = &detail.reason {
            write!(line, " reason {}", wire_name(reason)).expect("writing to a String never fails");
        }
        if let Some(check) = &detail.check {
            write!(line, " check {}", wire_name(check)).expect("writing to a String never fails");
        }
    }
    line
}

fn cut(line: &str) -> String {
    match line.char_indices().nth(LINE_CHARS) {
        Some((end, _)) => format!("{}{CUT_MARK}", &line[..end]),
        None => line.to_owned(),
    }
}
