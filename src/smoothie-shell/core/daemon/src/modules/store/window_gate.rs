use std::fs;
use std::os::fd::BorrowedFd;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::mailbox::CmdError;
use crate::modules::settings::watched::Watched;
use crate::util::pidfd_pid;

const BLOCKED: &str = "blocked";
const ONLY_THE_STORE: &str = "Only the Store can update firmware.";
const OPEN_AGAIN: &str = "Close the Store and open it again to update firmware.";
const KERNEL_TOO_OLD: &str = "This kernel is too old to install firmware updates from the Store.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StoreWindow {
    Closed,
    Started { pid: u32 },
    Adopted,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Sender {
    pub(super) pid: Option<u32>,
    pub(super) program: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    SenderGone,
    WindowClosed,
    WindowAdopted,
    NotTheWindow,
    OtherProgram,
    KernelTooOld,
}

impl Refusal {
    fn reason(self) -> &'static str {
        match self {
            Refusal::SenderGone => "the connection's process is gone or unknown",
            Refusal::WindowClosed => "the Store window isn't open",
            Refusal::WindowAdopted => "the Store window was started before this core",
            Refusal::NotTheWindow => "it isn't the Store window",
            Refusal::OtherProgram => "the Store window no longer runs the installed smoothie-ui",
            Refusal::KernelTooOld => "this kernel gives no SO_PEERPIDFD (Linux 6.5)",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Refusal::SenderGone | Refusal::WindowClosed | Refusal::NotTheWindow => ONLY_THE_STORE,
            Refusal::WindowAdopted | Refusal::OtherProgram => OPEN_AGAIN,
            Refusal::KernelTooOld => KERNEL_TOO_OLD,
        }
    }
}

#[must_use]
pub(super) fn needs_the_window(args: &Value) -> bool {
    args.get("kind").is_some() || !args.get("plan").is_some_and(Value::is_string)
}

pub(super) fn store_window(window: Option<&mut Watched>) -> StoreWindow {
    let Some(window) = window else {
        return StoreWindow::Closed;
    };
    if !window.alive() {
        return StoreWindow::Closed;
    }
    window
        .started_pid()
        .map_or(StoreWindow::Adopted, |pid| StoreWindow::Started { pid })
}

#[must_use]
pub(super) fn sender(proc_root: &Path, pidfd: Option<BorrowedFd<'_>>) -> Sender {
    let Some(pid) = pidfd.and_then(|pidfd| pidfd_pid::current(proc_root, pidfd)) else {
        return Sender::default();
    };
    Sender {
        pid: Some(pid),
        program: fs::read_link(proc_root.join(pid.to_string()).join("exe")).ok(),
    }
}

pub(super) fn verdict(
    window: StoreWindow,
    sender: &Sender,
    window_program: Option<&Path>,
) -> Result<(), Refusal> {
    let Some(sender_pid) = sender.pid else {
        return Err(Refusal::SenderGone);
    };
    let window_pid = match window {
        StoreWindow::Closed => return Err(Refusal::WindowClosed),
        StoreWindow::Adopted => return Err(Refusal::WindowAdopted),
        StoreWindow::Started { pid } => pid,
    };
    if sender_pid != window_pid {
        return Err(Refusal::NotTheWindow);
    }
    match (sender.program.as_deref(), window_program) {
        (Some(running), Some(installed)) if running == installed => Ok(()),
        _ => Err(Refusal::OtherProgram),
    }
}

#[must_use]
pub(super) fn refused(refusal: Refusal, sender: &Sender) -> CmdError {
    let pid = sender
        .pid
        .map_or_else(|| "unknown".to_string(), |pid| pid.to_string());
    log::warn!(
        "store: refused a firmware update from pid {pid}: {}",
        refusal.reason()
    );
    CmdError::new(BLOCKED, refusal.message().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::os::fd::{AsFd, AsRawFd};
    use std::os::unix::fs::symlink;

    use serde_json::json;

    const WINDOW: u32 = 4242;
    const INSTALLED: &str = "/usr/bin/smoothie-ui";

    fn sent_from(pid: u32, program: &str) -> Sender {
        Sender {
            pid: Some(pid),
            program: Some(PathBuf::from(program)),
        }
    }

    fn judged(window: StoreWindow, sender: &Sender) -> Result<(), Refusal> {
        verdict(window, sender, Some(Path::new(INSTALLED)))
    }

    #[test]
    fn the_window_core_started_may_update_firmware() {
        let started = StoreWindow::Started { pid: WINDOW };
        assert_eq!(judged(started, &sent_from(WINDOW, INSTALLED)), Ok(()));
    }

    #[test]
    fn any_other_client_is_not_the_window() {
        let started = StoreWindow::Started { pid: WINDOW };
        assert_eq!(
            judged(started, &sent_from(WINDOW + 1, INSTALLED)),
            Err(Refusal::NotTheWindow)
        );
    }

    #[test]
    fn an_adopted_window_is_refused_even_when_it_runs_the_installed_store() {
        assert_eq!(
            judged(StoreWindow::Adopted, &sent_from(WINDOW, INSTALLED)),
            Err(Refusal::WindowAdopted)
        );
    }

    #[test]
    fn nothing_is_the_window_while_it_is_closed() {
        assert_eq!(
            judged(StoreWindow::Closed, &sent_from(WINDOW, INSTALLED)),
            Err(Refusal::WindowClosed)
        );
    }

    #[test]
    fn a_sender_with_no_living_process_is_refused_whatever_pid_it_once_had() {
        let started = StoreWindow::Started { pid: WINDOW };
        assert_eq!(
            judged(started, &Sender::default()),
            Err(Refusal::SenderGone)
        );
    }

    #[test]
    fn the_windows_pid_running_another_or_a_replaced_program_is_refused() {
        let started = StoreWindow::Started { pid: WINDOW };
        for program in [
            "/home/someone/.local/bin/smoothie-ui",
            "/usr/bin/smoothie-ui (deleted)",
        ] {
            assert_eq!(
                judged(started, &sent_from(WINDOW, program)),
                Err(Refusal::OtherProgram)
            );
        }
        let unread = Sender {
            pid: Some(WINDOW),
            program: None,
        };
        assert_eq!(judged(started, &unread), Err(Refusal::OtherProgram));
        assert_eq!(
            verdict(started, &sent_from(WINDOW, INSTALLED), None),
            Err(Refusal::OtherProgram)
        );
    }

    #[test]
    fn only_a_stored_plan_id_skips_the_window_check() {
        assert!(!needs_the_window(&json!({ "plan": "plan-3" })));
        assert!(needs_the_window(
            &json!({ "plan": "plan-3", "kind": "firmware", "device": "d", "version": "2" })
        ));
        assert!(needs_the_window(
            &json!({ "kind": "firmware", "device": "d", "version": "2" })
        ));
        assert!(needs_the_window(
            &json!({ "plan": { "kind": "firmware", "device": "d", "version": "1.2", "anyway": false } })
        ));
        assert!(needs_the_window(&json!({ "plan": { "kind": "packages" } })));
        assert!(needs_the_window(&json!({ "plan": 3 })));
        assert!(needs_the_window(&json!({})));
    }

    struct FakeProc(PathBuf);

    impl FakeProc {
        fn made(name: &str) -> FakeProc {
            let root =
                std::env::temp_dir().join(format!("store-gate-{name}-{}", std::process::id()));
            fs::create_dir_all(root.join("self/fdinfo")).unwrap();
            FakeProc(root)
        }

        fn with_window_and_fdinfo(&self, pidfd: &File, fdinfo: &str) {
            let fdinfo_path = self
                .0
                .join("self/fdinfo")
                .join(pidfd.as_raw_fd().to_string());
            fs::write(fdinfo_path, fdinfo).unwrap();
            fs::create_dir_all(self.0.join(WINDOW.to_string())).unwrap();
            symlink(INSTALLED, self.0.join(WINDOW.to_string()).join("exe")).unwrap();
        }
    }

    impl Drop for FakeProc {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn a_sender_is_read_through_its_pidfd_then_its_exe() {
        let root = FakeProc::made("living");
        let pidfd = File::open("/dev/null").unwrap();
        let fdinfo = format!("pos:\t0\nPid:\t{WINDOW}\nNSpid:\t{WINDOW}\n");
        root.with_window_and_fdinfo(&pidfd, &fdinfo);
        let read = sender(&root.0, Some(pidfd.as_fd()));
        assert_eq!(read, sent_from(WINDOW, INSTALLED));
    }

    #[test]
    fn a_sender_whose_process_ended_has_no_pid_though_the_number_is_now_the_windows() {
        let root = FakeProc::made("ended");
        let pidfd = File::open("/dev/null").unwrap();
        root.with_window_and_fdinfo(&pidfd, "pos:\t0\nPid:\t-1\nNSpid:\t-1\n");
        let read = sender(&root.0, Some(pidfd.as_fd()));
        assert_eq!(read, Sender::default());
        assert_eq!(
            judged(StoreWindow::Started { pid: WINDOW }, &read),
            Err(Refusal::SenderGone)
        );
    }

    #[test]
    fn a_connection_core_took_no_pidfd_of_has_no_sender() {
        let root = FakeProc::made("none");
        let read = sender(&root.0, None);
        assert_eq!(read, Sender::default());
    }
}
