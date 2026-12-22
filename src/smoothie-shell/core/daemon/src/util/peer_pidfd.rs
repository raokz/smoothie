use std::ffi::{c_int, c_void};
use std::io;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;

use rustix::io::Errno;

const SOL_SOCKET: c_int = 1;
const SO_PEERPIDFD: c_int = 77;

unsafe extern "C" {
    fn getsockopt(
        socket: c_int,
        level: c_int,
        name: c_int,
        value: *mut c_void,
        length: *mut u32,
    ) -> c_int;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelSupport {
    Given,
    TooOld,
}

#[must_use]
pub fn kernel_support() -> KernelSupport {
    let probed = UnixStream::pair().and_then(|(ours, _theirs)| of_connected(ours.as_fd()));
    match probed {
        Err(error) if error.raw_os_error() == Some(Errno::NOPROTOOPT.raw_os_error()) => {
            KernelSupport::TooOld
        }
        _ => KernelSupport::Given,
    }
}

pub fn of_connected(socket: BorrowedFd<'_>) -> io::Result<OwnedFd> {
    let mut pidfd: c_int = -1;
    let mut length = u32::try_from(size_of::<c_int>()).expect("an int's size fits a socklen_t");
    // SAFETY: value and length point at locals that outlive the call, and length holds the size
    // of the int behind value, the most SO_PEERPIDFD writes.
    let answer = unsafe {
        getsockopt(
            socket.as_raw_fd(),
            SOL_SOCKET,
            SO_PEERPIDFD,
            (&raw mut pidfd).cast(),
            &raw mut length,
        )
    };
    if answer != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success the kernel put a new descriptor in pidfd, which nothing else owns.
    Ok(unsafe { OwnedFd::from_raw_fd(pidfd) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    use crate::util::pidfd_pid;

    #[test]
    fn the_peer_of_a_connection_is_the_process_that_made_it() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let peer = of_connected(ours.as_fd()).unwrap();
        assert_eq!(
            pidfd_pid::current(Path::new(pidfd_pid::PROC), peer.as_fd()),
            Some(std::process::id())
        );
        drop(theirs);
    }
}
