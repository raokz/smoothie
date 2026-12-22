use serde_json::Value;

use super::progress::Changes;
use super::progress::Progress;
use crate::live::Live;
use crate::pacman::PackageDbsError;

pub(crate) enum Report {
    Progress(Value),
    Ended { job: Value, after: After },
}

pub(crate) enum After {
    RereadPackages(Box<Result<Live, PackageDbsError>>),
    RereadFirmware,
    Nothing,
}

pub(crate) struct Run<R: Fn(Report)> {
    pub(crate) progress: Progress,
    shown: Value,
    report: R,
    reached: Reached,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reached {
    Running,
    ReportingEnd,
    EndReported,
}

impl<R: Fn(Report)> Run<R> {
    #[must_use]
    pub(crate) fn new(progress: Progress, report: R) -> Run<R> {
        Run {
            shown: progress.to_json(),
            progress,
            report,
            reached: Reached::Running,
        }
    }

    pub(crate) fn report_end(&mut self, after: After) {
        self.reached = Reached::ReportingEnd;
        (self.report)(Report::Ended {
            job: self.progress.to_json(),
            after,
        });
        self.reached = Reached::EndReported;
    }

    pub(crate) fn show(&mut self) {
        let now = self.progress.to_json();
        if now == self.shown {
            return;
        }
        self.shown = now.clone();
        (self.report)(Report::Progress(now));
    }
}

impl<R: Fn(Report)> Drop for Run<R> {
    fn drop(&mut self) {
        match self.reached {
            Reached::Running => {}
            Reached::ReportingEnd | Reached::EndReported => return,
        }
        self.progress.ended_unexpectedly();
        let after = match self.progress.changes() {
            Changes::Packages => After::Nothing,
            Changes::Firmware => After::RereadFirmware,
        };
        self.report_end(after);
    }
}
