use smoothie_install_proto::AnswerValues;
use smoothie_install_proto::EngineMsg;
use smoothie_install_proto::Failure;
use smoothie_install_proto::RepairTaskStatus;

use super::Effect;
use super::Install;
use super::Requester;
use super::effect::Audience;
use super::failure::step_failed;
use super::install::refuse;
use super::install::reply_ok;
use crate::log_report::LogFacts;
use crate::log_report::LogReport;
use crate::log_report::PrivateWords;
use crate::steps::StepError;

impl Install {
    pub(super) fn log_report_read(
        &self,
        requester: Requester,
        result: Result<LogFacts, StepError>,
        connected_wifi: Option<String>,
    ) -> Vec<Effect> {
        let facts = match result {
            Ok(facts) => facts,
            Err(error) => return refuse(requester, step_failed(&error)),
        };
        let report = LogReport::new(&facts, &self.private_words(connected_wifi), self.failure());
        vec![
            Effect::Send {
                to: Audience::One(requester.conn),
                msg: EngineMsg::LogReport {
                    id: requester.id,
                    text: report.text,
                    link: report.link,
                },
            },
            reply_ok(requester),
        ]
    }

    pub(super) fn remember_private_words(&mut self) {
        let values = self.answers.values();
        learn_from(&mut self.said_words, values);
    }

    fn private_words(&self, connected_wifi: Option<String>) -> PrivateWords {
        let mut words = self.said_words.clone();
        learn_from(&mut words, self.answers.values());
        words.wifi.extend(connected_wifi);
        words
    }

    fn failure(&self) -> Option<&Failure> {
        if let Some(stopped) = &self.stopped {
            return Some(&stopped.failure);
        }
        let repair = self.repair.as_ref()?;
        let task_failure = repair.task.as_ref().and_then(|task| match &task.status {
            RepairTaskStatus::Failed { failure } => Some(failure),
            RepairTaskStatus::Running { .. } | RepairTaskStatus::Done => None,
        });
        task_failure.or(repair.terminal_failure.as_ref())
    }
}

fn learn_from(words: &mut PrivateWords, values: AnswerValues) {
    if let Some(user) = values.user {
        words.users.insert(user.name);
        words.full_names.insert(user.full_name);
    }
    words.hosts.extend(values.hostname);
    words.wifi.extend(values.wifi_ssid);
}
