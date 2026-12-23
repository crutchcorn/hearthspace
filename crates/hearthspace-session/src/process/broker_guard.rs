//! A broker can cross an SELinux domain on exec, clearing PR_SET_PDEATHSIG.
//! Keep an independent observer in its new session before exec. It holds only
//! pidfds, never the supervisor's sockets, lock files or exec-error pipe.
use nix::libc;
use std::io;

/// Called only in the broker's pre_exec hook after setsid and arming PDEATHSIG.
/// Neither branch may allocate, lock, or run inherited destructors.
pub(super) unsafe fn arm(supervisor: libc::pid_t) -> io::Result<()> {
    // SAFETY: Linux pidfd_open returns close-on-exec descriptors. The caller
    // has already installed stdin/stdout/stderr, so both descriptors are >= 3.
    unsafe {
        let owner = libc::syscall(libc::SYS_pidfd_open, supervisor, 0) as i32;
        if owner < 0 {
            return Err(io::Error::last_os_error());
        }
        if libc::getppid() != supervisor {
            return Err(io::Error::from_raw_os_error(libc::ESRCH));
        }
        let broker = libc::syscall(libc::SYS_pidfd_open, libc::getpid(), 0) as i32;
        if broker < 0 {
            return Err(io::Error::last_os_error());
        }
        // Fork semantics, with no shared memory or atfork callbacks. The
        // observer exits exclusively via _exit, even on setup failure.
        match libc::syscall(libc::SYS_clone, libc::SIGCHLD, 0, 0, 0, 0) {
            -1 => Err(io::Error::last_os_error()),
            0 => observe(owner, broker),
            _ => Ok(()),
        }
    }
}

unsafe fn observe(owner: i32, broker: i32) -> ! {
    // SAFETY: this is the isolated observer. Pin both identities before
    // closing every other inherited descriptor. No numeric PID is signalled.
    unsafe {
        if libc::dup2(owner, 0) < 0
            || libc::dup2(broker, 1) < 0
            || libc::syscall(libc::SYS_close_range, 2u32, u32::MAX, 0) < 0
        {
            libc::syscall(libc::SYS_pidfd_send_signal, broker, libc::SIGKILL, 0, 0);
            libc::_exit(1);
        }
        let mut fds = [
            libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: 1,
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        loop {
            if libc::poll(fds.as_mut_ptr(), 2, -1) >= 0 {
                if fds[1].revents != 0 {
                    libc::_exit(0);
                }
                break;
            }
            if io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                break;
            }
        }
        libc::syscall(libc::SYS_pidfd_send_signal, 1, libc::SIGKILL, 0, 0);
        libc::_exit(0);
    }
}
