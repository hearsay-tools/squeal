//! Unbuffered OS receipts. Dedicated stdin and output pipes, not shared
//! readers/writers. Never change O_NONBLOCK on an inherited description.
use super::{Entry, Stream};
use std::{
    io,
    os::fd::{AsFd, AsRawFd, BorrowedFd},
    time::Instant,
};

pub const MAX_STDIN_BYTES: usize = 1024 * 1024;

pub struct Streams<'a> {
    input: BorrowedFd<'a>,
    out: BorrowedFd<'a>,
    err: BorrowedFd<'a>,
}
impl<'a> Streams<'a> {
    pub fn new(input: &'a impl AsFd, out: &'a impl AsFd, err: &'a impl AsFd) -> Self {
        Self {
            input: input.as_fd(),
            out: out.as_fd(),
            err: err.as_fd(),
        }
    }
    pub(super) fn read(&self, entry: &Entry) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut chunk = [0; 8192];
        while ready(self.input, libc::POLLIN, entry.deadline, entry) {
            let cap = chunk.len().min(MAX_STDIN_BYTES + 1 - bytes.len());
            match rustix::io::read(self.input, &mut chunk[..cap]) {
                Ok(0) => return Some(bytes),
                Ok(n) if bytes.len() + n <= MAX_STDIN_BYTES => bytes.extend_from_slice(&chunk[..n]),
                Err(rustix::io::Errno::INTR | rustix::io::Errno::AGAIN) => continue,
                _ => break,
            }
        }
        None
    }
    pub(super) fn write(
        &self,
        stream: Stream,
        mut bytes: &[u8],
        end: Instant,
        entry: &Entry,
    ) -> bool {
        let fd = match stream {
            Stream::Out => self.out,
            Stream::Err => self.err,
        };
        while !bytes.is_empty() && ready(fd, libc::POLLOUT, end, entry) {
            // POLLOUT promises a normal pipe write up to PIPE_BUF. Use the
            // portable minimum and check the same absolute deadline each time.
            let chunk = &bytes[..bytes.len().min(512)];
            match rustix::io::write(fd, chunk) {
                Ok(0) => break,
                Ok(n) => bytes = &bytes[n..],
                Err(rustix::io::Errno::INTR | rustix::io::Errno::AGAIN) => continue,
                Err(_) => break,
            }
        }
        bytes.is_empty() && entry.active(end)
    }
}

#[allow(unsafe_code)]
fn ready(fd: BorrowedFd<'_>, events: i16, end: Instant, entry: &Entry) -> bool {
    let mut p = libc::pollfd {
        fd: fd.as_raw_fd(),
        events,
        revents: 0,
    };
    while entry.active(end) {
        let ms = end
            .saturating_duration_since(Instant::now())
            .as_nanos()
            .div_ceil(1_000_000)
            .min(25);
        // SAFETY: one live pollfd backed by the borrowed descriptor.
        let n = unsafe { libc::poll(&mut p, 1, ms as i32) };
        if n > 0 {
            return p.revents & (events | libc::POLLHUP) != 0 && entry.active(end);
        }
        if n < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            break;
        }
    }
    false
}
