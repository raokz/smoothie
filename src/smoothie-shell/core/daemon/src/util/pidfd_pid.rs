use std::fs;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::path::Path;

pub const PROC: &str = "/proc";
const PID_FIELD: &str = "Pid:";

#[must_use]
pub fn current(proc_root: &Path, pidfd: BorrowedFd<'_>) -> Option<u32> {
    let fdinfo = proc_root
        .join("self/fdinfo")
        .join(pidfd.as_raw_fd().to_string());
    pid_in(&fs::read_to_string(fdinfo).ok()?)
}

fn pid_in(fdinfo: &str) -> Option<u32> {
    fdinfo
        .lines()
        .find_map(|line| line.strip_prefix(PID_FIELD))
        .and_then(|pid| pid.trim().parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::{AsFd, OwnedFd};
    use std::process::Command;

    use rustix::process::{Pid, PidfdFlags};

    fn opened(pid: u32) -> OwnedFd {
        let pid = Pid::from_raw(i32::try_from(pid).unwrap()).unwrap();
        rustix::process::pidfd_open(pid, PidfdFlags::empty()).unwrap()
    }

    #[test]
    fn a_living_process_reads_as_its_pid() {
        let own = opened(std::process::id());
        assert_eq!(
            current(Path::new(PROC), own.as_fd()),
            Some(std::process::id())
        );
    }

    #[test]
    fn a_reaped_process_reads_as_none_so_its_pid_can_never_be_mistaken_for_a_new_one() {
        let mut child = Command::new("true").spawn().unwrap();
        let pidfd = opened(child.id());
        assert_eq!(current(Path::new(PROC), pidfd.as_fd()), Some(child.id()));
        child.wait().unwrap();
        assert_eq!(current(Path::new(PROC), pidfd.as_fd()), None);
    }

    #[test]
    fn the_namespaced_pid_line_is_not_the_pid() {
        assert_eq!(pid_in("pos:\t0\nNSpid:\t7\nPid:\t42\n"), Some(42));
        assert_eq!(pid_in("pos:\t0\nPid:\t-1\nNSpid:\t-1\n"), None);
        assert_eq!(pid_in("pos:\t0\n"), None);
    }
}
