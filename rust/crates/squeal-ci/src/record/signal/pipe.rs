//! One process-lifetime self-pipe. Never close the write descriptor under
//! an interrupted handler, including when restoring the last disposition.
use super::STATE;
use std::{
    io,
    os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd},
    sync::atomic::{AtomicI32, AtomicU32, Ordering},
};

pub(super) const RESERVE: u8 = 0;
pub(super) const WAKE: u8 = 255;
static WRITE: AtomicI32 = AtomicI32::new(-1);
static OVERFLOW: AtomicU32 = AtomicU32::new(0);

#[cfg(target_os = "linux")]
use libc::__errno_location as errno;
#[cfg(target_os = "macos")]
use libc::__error as errno;

fn send(byte: u8) -> bool {
    let fd = WRITE.load(Ordering::Acquire);
    // SAFETY: one byte, copied by write before returning. Only called
    // after publishing the permanent nonblocking descriptor.
    unsafe {
        while libc::write(fd, (&raw const byte).cast(), 1) < 0 {
            if *errno() != libc::EINTR {
                return false;
            }
        }
    }
    true
}

pub(super) extern "C" fn forward(signal: libc::c_int) {
    // SAFETY: errno is thread-local. Only lock-free atomics and write run
    // here. All installed signal numbers fit in the overflow mask.
    unsafe {
        let ptr = errno();
        let saved = *ptr;
        if !send(signal as u8) {
            // A full pipe must not lose cancellation. Coalesce like POSIX
            // standard signals, waking the pump if it drained in the meantime.
            OVERFLOW.fetch_or(1 << signal, Ordering::Release);
            send(WAKE);
        }
        *ptr = saved;
    }
}

pub(super) fn take_overflow() -> u32 {
    OVERFLOW.swap(0, Ordering::Acquire)
}

// Called under STATE before installing any handler or spawning the child.
pub(super) fn reserve() -> io::Result<()> {
    if WRITE.load(Ordering::Acquire) == -1 {
        let (reader, writer) = open()?;
        std::thread::Builder::new()
            .name("ci-forward".into())
            .spawn(move || pump(reader))?;
        WRITE.store(writer.into_raw_fd(), Ordering::Release);
    }
    if !send(RESERVE) {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn open() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [-1; 2];
    // SAFETY: pipe initializes both entries on success. Each new descriptor
    // is owned exactly once, including on any later setup failure.
    unsafe {
        if libc::pipe(fds.as_mut_ptr()) != 0 {
            return Err(io::Error::last_os_error());
        }
        let reader = OwnedFd::from_raw_fd(fds[0]);
        let writer = OwnedFd::from_raw_fd(fds[1]);
        for fd in fds {
            if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        if libc::fcntl(fds[1], libc::F_SETFL, libc::O_NONBLOCK) < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((reader, writer))
    }
}

fn pump(reader: OwnedFd) {
    let mut buf = [0u8; 256];
    loop {
        // SAFETY: the pump owns the blocking read end and the entire buffer.
        let n = unsafe { libc::read(reader.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
        if n < 0 {
            let err = io::Error::last_os_error();
            if err.kind() != io::ErrorKind::Interrupted {
                eprintln!("squeal ci record: reading signal pipe: {err}");
            }
            continue;
        }
        STATE.lock().unwrap().receive(&buf[..n as usize]);
    }
}
