use smoothie_install_proto::EngineMsg;

use super::*;
use crate::log_report::LogFacts;
use crate::state::effect::Audience;

fn facts() -> LogFacts {
    LogFacts {
        iso_build: "2026-12-10-17-03-00-00".to_owned(),
        machine: Some("Example Corp Laptop 14".to_owned()),
        log: "1766066705 format failed: tool_failed | mkfs.btrfs -L alice-laptop\n".to_owned(),
    }
}

fn report_sent(effects: &[Effect], id: u64) -> Option<(&str, &str)> {
    effects.iter().find_map(|effect| match effect {
        Effect::Send {
            to: Audience::One(ALICE),
            msg:
                EngineMsg::LogReport {
                    id: asked,
                    text,
                    link,
                },
        } if *asked == id => Some((text.as_str(), link.as_str())),
        _ => None,
    })
}

#[test]
fn a_failed_install_reports_to_the_one_who_asked_without_its_names() {
    let mut driver = Driver::asking(false).answered();
    driver.step(Step::Format, StepNews::Started);
    driver.step(Step::Format, StepNews::Failed(tool_error()));
    let effects = driver.send(Command::LogReport);
    let requester = driver.requester();
    assert!(matches!(jobs(&effects).as_slice(), [Job::LogReport { .. }]));
    let effects = driver.event(Event::LogReportRead {
        requester,
        result: Ok(facts()),
        connected_wifi: Some("Cafe Corner".to_owned()),
    });
    let (text, link) = report_sent(&effects, requester.id).expect("a log report");
    assert_eq!(
        text,
        "14:05:05 format failed: tool_failed | mkfs.btrfs -L <host>"
    );
    assert!(link.starts_with(crate::log_report::LINK_PREFIX));
    assert!(replied_ok(&effects));
}

#[test]
fn a_log_report_is_taken_while_the_engine_waits_on_its_own_work() {
    let mut driver = Driver::asking(false);
    driver.send(Command::Cancel);
    assert_eq!(
        refusal(&driver.send(Command::Finish)),
        Some(RequestRefusal::Busy)
    );
    let effects = driver.send(Command::LogReport);
    assert!(matches!(jobs(&effects).as_slice(), [Job::LogReport { .. }]));
    assert_eq!(refusal(&effects), None);
}

#[test]
fn a_log_that_cannot_be_read_refuses_the_report() {
    let mut driver = Driver::scanning();
    driver.send(Command::LogReport);
    let requester = driver.requester();
    let effects = driver.event(Event::LogReportRead {
        requester,
        result: Err(tool_error()),
        connected_wifi: None,
    });
    assert_eq!(report_sent(&effects, requester.id), None);
    assert_eq!(
        refusal(&effects),
        Some(RequestRefusal::StepFailed {
            error: ErrorCode::ToolFailed
        })
    );
}

#[test]
fn a_name_changed_after_a_failure_is_still_hidden_in_the_lines_it_wrote() {
    let mut driver = Driver::asking(false).answered();
    driver.step(Step::Format, StepNews::Started);
    driver.step(Step::Format, StepNews::Failed(tool_error()));
    let renamed = driver.send(Command::Answer(Answer::Hostname {
        name: "alice-desk".to_owned(),
    }));
    assert_eq!(refusal(&renamed), None);
    driver.send(Command::LogReport);
    let requester = driver.requester();
    let effects = driver.event(Event::LogReportRead {
        requester,
        result: Ok(facts()),
        connected_wifi: None,
    });
    let (text, _) = report_sent(&effects, requester.id).expect("a log report");
    assert!(!text.contains("alice-laptop"), "{text}");
}
