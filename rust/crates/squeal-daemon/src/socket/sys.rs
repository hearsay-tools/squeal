//! Nonblocking Unix connect (a full listen queue can block even a local probe)
//! and poll. std has neither a Unix connect timeout nor a readiness wait.
#![allow(unsafe_code)]

use std::io;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Instant;

pub(super) fn connect(path: &Path) -> io::Result<UnixStream> {
    // SAFETY: zero initializes a valid sockaddr_un, including the path terminator.
    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    let bytes = path.as_os_str().as_bytes();
    if bytes.len() >= addr.sun_path.len() || bytes.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    addr.sun_family = libc::AF_UNIX as _;
    let len = size_of_val(&addr) as libc::socklen_t;
    #[cfg(target_os = "macos")]
    {
        addr.sun_len = len as u8;
    }
    for (out, &byte) in addr.sun_path.iter_mut().zip(bytes) {
        *out = byte as _;
    }
    #[cfg(target_os = "linux")]
    let kind = libc::SOCK_STREAM | libc::SOCK_CLOEXEC;
    #[cfg(not(target_os = "linux"))]
    let kind = libc::SOCK_STREAM;
    // SAFETY: no pointer arguments. Transfer ownership only on success.
    let fd = unsafe { libc::socket(libc::AF_UNIX, kind, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: fresh owned Unix stream descriptor, not used after stream drops.
    let stream = unsafe { UnixStream::from_raw_fd(fd) };
    #[cfg(not(target_os = "linux"))]
    rustix::io::fcntl_setfd(&stream, rustix::io::FdFlags::CLOEXEC)?;
    stream.set_nonblocking(true)?;
    // SAFETY: addr is initialized and lives through connect, len is its size.
    if unsafe { libc::connect(fd, std::ptr::addr_of!(addr).cast(), len) } < 0 {
        // Even EINPROGRESS or EAGAIN is not proof of a stale socket.
        return Err(io::Error::last_os_error());
    }
    Ok(stream)
}

/// The process that listens at the other end, also before it accepts. None in
/// another pid namespace, or where the system does not tell (032-902).
#[cfg(target_os = "linux")]
pub(super) fn listener(stream: &UnixStream) -> Option<u32> {
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = size_of_val(&peer) as libc::socklen_t;
    let (level, name) = (libc::SOL_SOCKET, libc::SO_PEERCRED);
    let to = std::ptr::addr_of_mut!(peer).cast();
    // SAFETY: peer and len are initialized and live through the call.
    let got = unsafe { libc::getsockopt(stream.as_raw_fd(), level, name, to, &mut len) };
    let pid = u32::try_from(peer.pid).ok()?;
    (got == 0 && pid > 0).then_some(pid)
}
#[cfg(not(target_os = "linux"))]
pub(super) fn listener(_: &UnixStream) -> Option<u32> {
    None
}

/// Whether more than half of the files that this process may open are free: the
/// lowest free number is given out first. Else a hook asks again as before.
pub(super) fn spare(fd: &impl AsRawFd) -> bool {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: the call writes only to `limit`, which outlives it.
    let known = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } == 0;
    known && u64::try_from(fd.as_raw_fd()).is_ok_and(|n| n < limit.rlim_cur / 2)
}

pub(super) fn interest(fd: &impl AsRawFd, events: i16) -> libc::pollfd {
    libc::pollfd {
        fd: fd.as_raw_fd(),
        events,
        revents: 0,
    }
}

pub(super) fn poll(fds: &mut [libc::pollfd], deadline: Option<Instant>) -> io::Result<()> {
    loop {
        let timeout = deadline.map_or(-1, |end| {
            end.saturating_duration_since(Instant::now())
                .as_nanos()
                .div_ceil(1_000_000)
                .min(i32::MAX as _) as i32
        });
        // SAFETY: the slice contains exactly len writable pollfd entries.
        if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) } >= 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}
