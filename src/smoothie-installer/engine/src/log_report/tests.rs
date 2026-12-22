use std::fmt::Write;

use smoothie_install_proto::DiskEffect;
use smoothie_install_proto::ErrorAction;
use smoothie_install_proto::ErrorCode;
use smoothie_install_proto::ErrorDetail;
use smoothie_install_proto::Failure;
use smoothie_install_proto::Step;

use super::link::base64url_decoded;
use super::*;

const MORNING: u64 = 1_766_066_705;
const ENGINE: &str = env!("CARGO_PKG_VERSION");

fn facts(log: String) -> LogFacts {
    LogFacts {
        iso_build: "2026-12-10-17-03-00-00".to_owned(),
        machine: Some("Example Corp Laptop 14".to_owned()),
        log,
    }
}

fn alice() -> PrivateWords {
    PrivateWords {
        users: ["alice".to_owned()].into(),
        full_names: ["Alice Example".to_owned()].into(),
        hosts: ["alice-laptop".to_owned()].into(),
        wifi: ["Home".to_owned()].into(),
    }
}

fn copy_failed() -> Failure {
    Failure {
        code: ErrorCode::ToolFailed,
        step: Some(Step::WriteImage),
        disk_effect: DiskEffect::Untouched,
        detail: Some(ErrorDetail {
            tool: Some("/usr/bin/btrfstune -f -u /dev/mapper/root".to_owned()),
            exit_code: Some(1),
            stderr_tail: vec![
                "ERROR: open /dev/mapper/root failed".to_owned(),
                "alice-laptop: device busy".to_owned(),
            ],
            ..ErrorDetail::default()
        }),
        actions: vec![ErrorAction::Retry, ErrorAction::SaveLog],
    }
}

fn summary_in(link: &str) -> String {
    let packed = base64url_decoded(link.strip_prefix(LINK_PREFIX).unwrap());
    let unpacked = miniz_oxide::inflate::decompress_to_vec(&packed).unwrap();
    String::from_utf8(unpacked).unwrap()
}

fn noise(seed: u32, chars: usize) -> String {
    let mut state = seed.wrapping_mul(2_654_435_761) | 1;
    (0..chars)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            char::from_digit(state % 36, 36).unwrap()
        })
        .collect()
}

fn long_log(lines: u64) -> String {
    (0..lines).fold(String::new(), |mut log, line| {
        let seconds = MORNING + line;
        let mark = line * 7919;
        writeln!(
            log,
            "{seconds} step {line} ran /usr/bin/tool --flag {line:x}{mark:x} on /home/alice/files"
        )
        .expect("writing to a String never fails");
        log
    })
}

#[test]
fn the_text_is_the_whole_log_with_clock_times_and_no_names() {
    let log = format!(
        "{MORNING} the engine starts on ISO build 2026-12-10\n\
         {} apply_answers failed: useradd alice (Alice Example) | 192.168.1.20\n",
        MORNING + 60
    );
    let report = LogReport::new(&facts(log), &alice(), None);
    assert_eq!(
        report.text,
        "14:05:05 the engine starts on ISO build 2026-12-10\n\
         14:06:05 apply_answers failed: useradd <user> (<name>) | <ip>"
    );
}

#[test]
fn the_summary_names_the_failure_and_its_tool_then_the_log() {
    let log = format!("{MORNING} write_image started\n{MORNING} write_image failed\n");
    let report = LogReport::new(&facts(log), &alice(), Some(&copy_failed()));
    let expected = format!(
        "Smoothie install report\n\
         version: 2026-12-10-17-03-00-00 (engine {ENGINE})\n\
         machine: Example Corp Laptop 14\n\
         failed: write_image tool_failed\n\
         tool: /usr/bin/btrfstune -f -u /dev/mapper/root exited 1\n\
         \x20 ERROR: open /dev/mapper/root failed\n\
         \x20 <host>: device busy\n\
         --- log\n\
         write_image started\n\
         write_image failed"
    );
    assert_eq!(summary_in(&report.link), expected);
}

#[test]
fn without_a_failure_or_machine_the_report_still_has_its_version_and_log() {
    let mut facts = facts(format!("{MORNING} scan done\n"));
    facts.machine = None;
    let report = LogReport::new(&facts, &PrivateWords::default(), None);
    assert_eq!(
        summary_in(&report.link),
        format!(
            "Smoothie install report\nversion: 2026-12-10-17-03-00-00 (engine {ENGINE})\n--- log\nscan done"
        )
    );
}

#[test]
fn a_long_log_keeps_the_header_and_the_newest_lines_within_the_budget() {
    let report = LogReport::new(&facts(long_log(2000)), &alice(), Some(&copy_failed()));
    assert!(report.link.len() <= LINK_BUDGET, "{}", report.link.len());
    let summary = summary_in(&report.link);
    let (header, log) = summary.split_once("\n--- log\n").unwrap();
    assert!(header.starts_with("Smoothie install report\nversion: "));
    assert!(header.contains("\nfailed: write_image tool_failed\n"));
    assert!(header.ends_with("\n  <host>: device busy"));
    let newest = format!(
        "step 1999 ran /usr/bin/tool --flag 7cf{:x} on /home/<user>/files",
        1999 * 7919
    );
    assert!(log.ends_with(&newest));
    assert!(!log.contains("step 0 ran"));
    assert_eq!(report.text.lines().count(), 2000);
}

#[test]
fn a_header_too_long_for_the_budget_drops_its_oldest_stderr_lines() {
    let mut failure = copy_failed();
    let detail = failure.detail.as_mut().unwrap();
    detail.stderr_tail = (0..20)
        .map(|line| format!("{line} {}", noise(line, 100)))
        .collect();
    detail.tool = Some(noise(99, 400));
    let report = LogReport::new(&facts(long_log(50)), &alice(), Some(&failure));
    assert!(report.link.len() <= LINK_BUDGET, "{}", report.link.len());
    let summary = summary_in(&report.link);
    assert!(summary.starts_with("Smoothie install report\nversion: "));
    assert!(summary.contains("\n  19 "));
    assert!(!summary.contains("\n  0 "));
    assert!(summary.contains("step 49 ran"));
    assert!(!summary.contains("step 48 ran"));
}

#[test]
fn lines_without_a_time_are_kept_as_they_are() {
    let report = LogReport::new(&facts("no time here\n\n".to_owned()), &alice(), None);
    assert_eq!(report.text, "no time here");
}
