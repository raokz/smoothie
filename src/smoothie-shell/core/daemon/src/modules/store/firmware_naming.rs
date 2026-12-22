use std::collections::VecDeque;
use std::os::fd::OwnedFd;
use std::sync::Arc;

use serde_json::Value;

use crate::util::file_chooser::AskingApp;
use crate::util::requester;

use super::{APP_ID, NAME};

const ENDED_STAGES: [&str; 3] = ["done", "failed", "canceled"];
const SHOWN_IDS_KEPT: usize = 16;

pub(super) struct FirmwareNaming {
    backend: Arc<OwnedFd>,
    named: Option<NamedJob>,
    shown_ids: VecDeque<String>,
}

struct NamedJob {
    id: String,
    seen: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Progress {
    Running,
    Ended,
    NotShown,
}

fn shown_id(job_state: Option<&Value>) -> Option<&str> {
    job_state?.get("id")?.as_str()
}

fn progress_of(id: &str, job_state: Option<&Value>) -> Progress {
    if shown_id(job_state) != Some(id) {
        return Progress::NotShown;
    }
    let stage = job_state
        .and_then(|state| state.get("stage"))
        .and_then(Value::as_str);
    match stage {
        Some(stage) if ENDED_STAGES.contains(&stage) => Progress::Ended,
        _ => Progress::Running,
    }
}

impl FirmwareNaming {
    #[must_use]
    pub(super) fn new(backend: Arc<OwnedFd>) -> FirmwareNaming {
        FirmwareNaming {
            backend,
            named: None,
            shown_ids: VecDeque::new(),
        }
    }

    pub(super) fn job_accepted(&mut self, id: String, job_state: Option<&Value>) {
        let seen = match progress_of(&id, job_state) {
            Progress::Running => true,
            Progress::Ended => return,
            Progress::NotShown if self.was_shown(&id) => return,
            Progress::NotShown => false,
        };
        if self.named.is_none() {
            let store = AskingApp::of_the_shell(NAME, APP_ID);
            requester::name_process(Arc::clone(&self.backend), store);
        }
        self.named = Some(NamedJob { id, seen });
    }

    pub(super) fn job_changed(&mut self, job_state: Option<&Value>) {
        if let Some(id) = shown_id(job_state) {
            self.remember_shown(id);
        }
        let Some(named) = &mut self.named else {
            return;
        };
        match progress_of(&named.id, job_state) {
            Progress::Running => named.seen = true,
            Progress::NotShown if !named.seen => {}
            Progress::Ended | Progress::NotShown => self.forget(),
        }
    }

    fn was_shown(&self, id: &str) -> bool {
        self.shown_ids.iter().any(|shown| shown == id)
    }

    fn remember_shown(&mut self, id: &str) {
        if self.shown_ids.back().is_some_and(|last| last == id) {
            return;
        }
        if self.shown_ids.len() == SHOWN_IDS_KEPT {
            self.shown_ids.pop_front();
        }
        self.shown_ids.push_back(id.to_string());
    }

    fn forget(&mut self) {
        if self.named.take().is_some() {
            requester::forget_process(&self.backend);
        }
    }
}

impl Drop for FirmwareNaming {
    fn drop(&mut self) {
        self.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem;
    use std::process::{Child, Command};

    use rustix::process::{Pid, PidfdFlags};
    use serde_json::json;

    use crate::util::requester::Requester;

    struct Backend {
        child: Child,
        naming: FirmwareNaming,
    }

    impl Backend {
        fn started() -> Backend {
            let child = Command::new("sleep").arg("30").spawn().unwrap();
            let pid = Pid::from_raw(i32::try_from(child.id()).unwrap()).unwrap();
            let pidfd = rustix::process::pidfd_open(pid, PidfdFlags::empty()).unwrap();
            Backend {
                child,
                naming: FirmwareNaming::new(Arc::new(pidfd)),
            }
        }

        async fn prompt_names_the_store(&self) -> bool {
            let requester = Requester::of(self.child.id()).await.unwrap();
            requester.app.as_deref() == Some(NAME)
        }
    }

    impl Drop for Backend {
        fn drop(&mut self) {
            self.child.kill().ok();
            self.child.wait().ok();
        }
    }

    fn job(id: &str, kind: &str, stage: &str) -> Value {
        json!({ "id": id, "kind": kind, "stage": stage })
    }

    #[tokio::test]
    async fn a_package_job_never_names_the_store() {
        let mut backend = Backend::started();
        backend
            .naming
            .job_changed(Some(&job("job-1", "install", "auth")));
        assert!(!backend.prompt_names_the_store().await);
    }

    #[tokio::test]
    async fn a_firmware_job_names_the_store_only_while_it_runs() {
        let mut backend = Backend::started();
        backend
            .naming
            .job_accepted("job-2".to_string(), Some(&json!({})));
        assert!(backend.prompt_names_the_store().await);
        backend
            .naming
            .job_changed(Some(&job("job-2", "firmware", "auth")));
        assert!(backend.prompt_names_the_store().await);
        backend
            .naming
            .job_changed(Some(&job("job-2", "firmware", "done")));
        assert!(!backend.prompt_names_the_store().await);
    }

    #[tokio::test]
    async fn a_firmware_job_dismissed_after_it_ran_names_the_store_no_more() {
        let mut backend = Backend::started();
        let downloading = job("job-3", "firmware", "download");
        backend
            .naming
            .job_accepted("job-3".to_string(), Some(&downloading));
        backend.naming.job_changed(Some(&json!({})));
        assert!(!backend.prompt_names_the_store().await);
    }

    #[tokio::test]
    async fn a_firmware_job_that_ended_before_its_answer_came_is_never_named() {
        let mut backend = Backend::started();
        let ended = job("job-4", "firmware", "failed");
        backend
            .naming
            .job_accepted("job-4".to_string(), Some(&ended));
        assert!(!backend.prompt_names_the_store().await);
    }

    #[tokio::test]
    async fn a_firmware_job_whose_answer_came_after_it_ended_and_went_is_never_named() {
        let mut backend = Backend::started();
        backend
            .naming
            .job_changed(Some(&job("job-6", "firmware", "download")));
        backend
            .naming
            .job_changed(Some(&job("job-6", "firmware", "failed")));
        backend.naming.job_changed(Some(&json!({})));
        backend
            .naming
            .job_accepted("job-6".to_string(), Some(&json!({})));
        assert!(!backend.prompt_names_the_store().await);
    }

    #[tokio::test]
    async fn an_older_jobs_last_notes_after_the_answer_keep_the_name() {
        let mut backend = Backend::started();
        backend
            .naming
            .job_accepted("job-8".to_string(), Some(&job("job-7", "install", "done")));
        backend.naming.job_changed(Some(&json!({})));
        assert!(backend.prompt_names_the_store().await);
        backend
            .naming
            .job_changed(Some(&job("job-8", "firmware", "install")));
        backend.naming.job_changed(Some(&json!({})));
        assert!(!backend.prompt_names_the_store().await);
    }

    #[tokio::test]
    async fn a_backend_that_stops_mid_job_names_the_store_no_more() {
        let mut backend = Backend::started();
        let asking = job("job-5", "firmware", "auth");
        backend
            .naming
            .job_accepted("job-5".to_string(), Some(&asking));
        let stopped = FirmwareNaming::new(Arc::clone(&backend.naming.backend));
        drop(mem::replace(&mut backend.naming, stopped));
        assert!(!backend.prompt_names_the_store().await);
    }
}
