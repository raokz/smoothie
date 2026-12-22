use std::fs::File;
use std::io;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::io::Write;
use std::process::Child;
use std::process::ChildStdin;
use std::process::Command;
use std::process::Stdio;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::RecvTimeoutError;
use std::thread;

use super::cancel_switch::CancelSwitch;
use super::helper_call::HelperCall;
use super::progress::Failure;
use super::progress::HelperLine;
use super::progress::Progress;
use super::progress::Stage;
use super::run::After;
use super::run::Report;
use super::run::Run;
use super::smoothie_lock;
use super::smoothie_lock::SMOOTHIE_LOCK;
use super::smoothie_lock::WAIT_CHECK_EVERY;
use crate::live;
use crate::pacman::PACMAN_LOCK_FILE;

const PKEXEC: &str = "pkexec";
const HELPER: &str = "/usr/lib/smoothie/root/store-helper";
const CANCEL_LINE: &[u8] = b"cancel\n";

struct HelperProcess {
    child: Child,
}

pub(crate) fn started(
    progress: Progress,
    call: HelperCall,
    report: impl Fn(Report) + Send + 'static,
) -> io::Result<CancelSwitch> {
    let (asks, asked) = mpsc::channel();
    thread::Builder::new()
        .name("job".to_string())
        .spawn(move || {
            let mut run = Run::new(progress, report);
            run.through(&call, asked);
            let after = if run.progress.changed_system() {
                After::RereadPackages(Box::new(live::read_now()))
            } else {
                After::Nothing
            };
            run.report_end(after);
        })
        .map(|_| CancelSwitch::for_helper(asks))
}

impl<R: Fn(Report)> Run<R> {
    fn through(&mut self, call: &HelperCall, asked: Receiver<()>) {
        let Some(_smoothie_lock) = self.smoothie_lock_taken(&asked) else {
            return;
        };
        if call.verb.waits_for_pacman() && !self.pacman_finished(&asked) {
            return;
        }
        self.progress.enter(Stage::Auth);
        self.show();
        self.helper_ran(call, asked);
    }

    fn smoothie_lock_taken(&mut self, asked: &Receiver<()>) -> Option<File> {
        let lock = match smoothie_lock::opened() {
            Ok(lock) => lock,
            Err(error) => {
                log::warn!("opening {SMOOTHIE_LOCK}: {error}");
                self.progress.failed_before_helper(Failure::not_set_up());
                return None;
            }
        };
        loop {
            match smoothie_lock::taken(&lock) {
                Ok(true) => return Some(lock),
                Ok(false) => {}
                Err(error) => {
                    log::warn!("locking {SMOOTHIE_LOCK}: {error}");
                    self.progress.failed_before_helper(Failure::not_set_up());
                    return None;
                }
            }
            if self.canceled_while(Stage::WaitingLock, asked) {
                return None;
            }
        }
    }

    fn pacman_finished(&mut self, asked: &Receiver<()>) -> bool {
        let pacman_lock = live::pacman_db_folder().join(PACMAN_LOCK_FILE);
        while pacman_lock.exists() {
            if self.canceled_while(Stage::WaitingOther, asked) {
                return false;
            }
        }
        true
    }

    fn canceled_while(&mut self, stage: Stage, asked: &Receiver<()>) -> bool {
        self.progress.enter(stage);
        self.show();
        match asked.recv_timeout(WAIT_CHECK_EVERY) {
            Err(RecvTimeoutError::Timeout) => false,
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                self.progress.canceled_before_helper();
                true
            }
        }
    }

    fn helper_ran(&mut self, call: &HelperCall, asked: Receiver<()>) {
        let spawned = Command::new(PKEXEC)
            .arg(HELPER)
            .args(call.argv())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn();
        let mut helper = match spawned {
            Ok(child) => HelperProcess { child },
            Err(error) => {
                log::warn!("starting {PKEXEC} {HELPER}: {error}");
                self.progress.helper_exited(None);
                return;
            }
        };
        let input = helper
            .child
            .stdin
            .take()
            .expect("the helper's stdin is piped");
        let output = helper
            .child
            .stdout
            .take()
            .expect("the helper's stdout is piped");
        if let Err(error) = cancels_forwarded(asked, input) {
            log::warn!("this job can't be canceled: {error}");
        }
        self.followed(output);
        let exit_code = match helper.child.wait() {
            Ok(status) => status.code(),
            Err(error) => {
                log::warn!("waiting for {HELPER}: {error}");
                None
            }
        };
        self.progress.helper_exited(exit_code);
    }

    fn followed(&mut self, output: impl Read) {
        for line in BufReader::new(output).lines() {
            let line = match line {
                Ok(line) => line,
                Err(error) => {
                    log::warn!("reading {HELPER}: {error}");
                    return;
                }
            };
            match HelperLine::parsed(&line) {
                Some(heard) => self.progress.heard(heard),
                None => log::info!("{HELPER} said: {line}"),
            }
            self.show();
        }
    }
}

impl Drop for HelperProcess {
    fn drop(&mut self) {
        if self.child.try_wait().is_ok_and(|ended| ended.is_some()) {
            return;
        }
        match self.child.kill() {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                log::info!("{HELPER} runs as root and outlived its job, so the job waits for it");
            }
            Err(error) => log::warn!(
                "{HELPER} outlived its job and can't be stopped, so the job waits: {error}"
            ),
        }
        if let Err(error) = self.child.wait() {
            log::warn!("waiting for {HELPER} after its job stopped: {error}");
        }
    }
}

fn cancels_forwarded(asked: Receiver<()>, mut input: ChildStdin) -> io::Result<()> {
    thread::Builder::new()
        .name("job-cancel".to_string())
        .spawn(move || {
            for () in asked {
                if input.write_all(CANCEL_LINE).is_err() {
                    return;
                }
            }
        })
        .map(drop)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::Path;

    use serde_json::json;

    use super::*;

    const INSTALL_THAT_ENDS_DONE: &str = concat!(
        "{\"started\": true}\n",
        "{\"stage\": \"install\"}\n",
        "{\"changing\": true}\n",
        "{\"done\": {\"unchanged\": false}}\n",
        "{\"log\": \"warning: /etc/gimp/gimprc installed as /etc/gimp/gimprc.pacnew\"}\n",
    );

    #[test]
    fn an_end_stage_is_shown_live_and_always_with_its_end_time() {
        let plan = json!({"id": "plan-1", "kind": "install", "title": "GIMP"});
        let progress = Progress::for_plan("job-1".to_string(), &plan);
        let stages_shown = RefCell::new(Vec::new());
        let mut run = Run::new(progress, |report| {
            if let Report::Progress(shown) = report {
                stages_shown.borrow_mut().push(shown);
            }
        });
        run.followed(INSTALL_THAT_ENDS_DONE.as_bytes());
        drop(run);
        let stages_shown = stages_shown.into_inner();
        let stages: Vec<&str> = stages_shown
            .iter()
            .map(|shown| shown["stage"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(stages, ["plan", "install", "install", "done", "done"]);
        for shown in &stages_shown {
            let has_end_stage = shown["stage"] == "done";
            assert_eq!(has_end_stage, !shown["ended"].is_null());
        }
        assert_eq!(stages_shown[4]["outcome"]["pacnew"], 1);
    }

    #[test]
    fn a_helper_that_outlives_its_job_is_stopped_and_reaped() {
        let child = Command::new("sleep").arg("30").spawn().unwrap();
        let pid = child.id();
        drop(HelperProcess { child });
        assert!(!Path::new(&format!("/proc/{pid}")).exists());
    }

    #[test]
    fn a_job_thread_that_stops_early_still_reports_a_failed_end() {
        let plan = json!({"id": "plan-1", "kind": "install", "title": "GIMP"});
        let progress = Progress::for_plan("job-1".to_string(), &plan);
        let ends_reported = RefCell::new(Vec::new());
        let run = Run::new(progress, |report| {
            if let Report::Ended { job, .. } = report {
                ends_reported.borrow_mut().push(job);
            }
        });
        drop(run);
        let ends_reported = ends_reported.into_inner();
        assert_eq!(ends_reported.len(), 1);
        assert_eq!(ends_reported[0]["stage"], "failed");
        assert!(!ends_reported[0]["ended"].is_null());
    }

    #[test]
    fn a_job_that_stops_after_its_helper_said_done_still_reports_done() {
        let plan = json!({"id": "plan-1", "kind": "install", "title": "GIMP"});
        let progress = Progress::for_plan("job-1".to_string(), &plan);
        let ends_reported = RefCell::new(Vec::new());
        let mut run = Run::new(progress, |report| {
            if let Report::Ended { job, .. } = report {
                ends_reported.borrow_mut().push(job);
            }
        });
        run.followed(INSTALL_THAT_ENDS_DONE.as_bytes());
        drop(run);
        let ends_reported = ends_reported.into_inner();
        assert_eq!(ends_reported.len(), 1);
        assert_eq!(ends_reported[0]["stage"], "done");
    }

    #[test]
    fn an_end_report_that_panics_is_not_made_again_as_it_unwinds() {
        let plan = json!({"id": "plan-1", "kind": "install", "title": "GIMP"});
        let progress = Progress::for_plan("job-1".to_string(), &plan);
        let (ends, ended) = mpsc::channel();
        let job = thread::spawn(move || {
            let mut run = Run::new(progress, move |report| {
                if let Report::Ended { .. } = report {
                    ends.send(()).unwrap();
                    panic!("the end can't be reported");
                }
            });
            run.report_end(After::Nothing);
        });
        assert!(job.join().is_err());
        assert_eq!(ended.iter().count(), 1);
    }
}
