//! Only the parent pipe ends are nonblocking. Never join a blocked read or write
//! (another process may inherit any of the child's three descriptors).
#![allow(unsafe_code)]

use std::io;
use std::os::fd::AsRawFd;
use std::time::Duration;

pub(super) fn nonblocking(pipe: &impl AsRawFd) -> io::Result<()> {
    // SAFETY: the owner holds this open descriptor through both calls.
    let fd = pipe.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn poll(read: &[i32], write: Option<i32>, timeout: Duration) -> io::Result<()> {
    let mut fds = [libc::pollfd {
        fd: -1,
        events: libc::POLLIN,
        revents: 0,
    }; 4];
    for (entry, &fd) in fds.iter_mut().zip(read) {
        entry.fd = fd;
    }
    if let Some(fd) = write {
        fds[3].fd = fd;
        fds[3].events = libc::POLLOUT;
    }
    let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
    // SAFETY: poll borrows exactly the initialized array for the call.
    if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, ms) } < 0 {
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
    Ok(())
}
