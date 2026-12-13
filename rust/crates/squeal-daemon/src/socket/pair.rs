//! One private development operation, optionally followed by its one verdict.
//! No greeting, endpoint lookup, retries or service ownership. These are opaque
//! packets: use `socket::native` at the join to encode the full outgoing frames
//! and validate each incoming body against its original request **before use**.
//! An I/O error (even on closing) is ambiguous, not evidence of no commit.

#[cfg(feature = "daemon-allocator")]
mod child;
#[cfg(feature = "daemon-allocator")]
pub use child::inherited;
pub mod slow;

use super::{Scratch, VERSION, check, invalid, sys, transport};
use std::io::{self, Read};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(2);
const REAP: Duration = Duration::from_millis(20);
pub const ENTRY: &str = "private-pair";

/// Owns only the direct, expendable child. Never an endpoint pid or a group.
/// Intended for the dedicated hook process, before taking any lifetime lock.
#[must_use = "finish the operation or send its exact terminal verdict"]
pub struct Pair {
    stream: UnixStream,
    child: Child,
    by: Instant,
    io_by: Instant,
}

impl Pair {
    /// `dev` is the trusted absolute development executable. `token` is a
    /// fresh non-secret pair incarnation, NOT a report, wait or history id.
    /// No settings, hook input or session environment go on the command line.
    pub fn start(
        dev: &Path,
        scratch: &Scratch,
        anchor: &Path,
        token: &str,
        packet: &[u8],
        by: Instant,
    ) -> io::Result<(Self, Vec<u8>)> {
        let by = by.min(Instant::now() + LIMIT);
        let mut pair = Self::spawn(dev, scratch, anchor, token, ENTRY, packet, by)?;
        let io_by = pair.io_by;
        transport::write(&mut pair.stream, packet, io_by)?;
        let reply = transport::read_body(&mut pair.stream, transport::MAX_REPLY, io_by)?;
        check(io_by)?;
        Ok((pair, reply))
    }

    fn spawn(
        dev: &Path,
        scratch: &Scratch,
        anchor: &Path,
        token: &str,
        entry: &str,
        packet: &[u8],
        by: Instant,
    ) -> io::Result<Self> {
        let io_by = by.checked_sub(REAP).ok_or(io::ErrorKind::TimedOut)?;
        check(io_by)?;
        if !dev.is_absolute() || !valid_token(token) || anchor.as_os_str().len() > 4096 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        frame(packet, transport::MAX_REQUEST)?;
        scratch.validate_root(anchor)?;
        let (stream, peer) = UnixStream::pair()?;
        stream.set_nonblocking(true)?;
        peer.set_nonblocking(true)?;
        let mut command = Command::new(dev);
        command
            .arg(entry)
            .arg(anchor)
            .args([scratch.clone_id(), token, VERSION]);
        command
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::from(OwnedFd::from(peer)))
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        isolate(&mut command)?;
        check(io_by)?;
        let child = command.spawn()?;
        drop(command); // the parent must not keep the peer alive on early exit
        Ok(Self {
            stream,
            child,
            by,
            io_by,
        })
    }

    /// Only after validating a held reply. No new budget and no new child.
    pub fn verdict(mut self, packet: &[u8]) -> io::Result<Vec<u8>> {
        frame(packet, transport::MAX_REQUEST)?;
        transport::write(&mut self.stream, packet, self.io_by)?;
        self.stream.shutdown(Shutdown::Write)?;
        let reply = transport::read_body(&mut self.stream, transport::MAX_REPLY, self.io_by)?;
        self.complete()?;
        Ok(reply)
    }

    /// Immediate reply, or abandon without voting. EOF never acknowledges.
    pub fn finish(mut self) -> io::Result<()> {
        // An immediate child may already have closed its end. Still demand
        // clean read EOF and successful exit, not just a disconnected socket.
        if let Err(e) = self.stream.shutdown(Shutdown::Write)
            && e.kind() != io::ErrorKind::NotConnected
        {
            return Err(e);
        }
        self.complete()
    }

    fn complete(&mut self) -> io::Result<()> {
        eof(&mut self.stream, self.io_by)?;
        let status = loop {
            check(self.io_by)?;
            if let Some(status) = self.child.try_wait()? {
                break status;
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        check(self.by)?;
        if !status.success() {
            return Err(io::Error::other("private operation failed"));
        }
        Ok(())
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        // Disconnect first. Even a failed receive can follow a committed job.
        // Never leave a worker or reaper thread running in the caller.
        let _ = self.stream.shutdown(Shutdown::Both);
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn valid_token(token: &str) -> bool {
    token.len() == 32
        && token
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn frame(packet: &[u8], max: usize) -> io::Result<()> {
    let (header, body) = packet.split_at_checked(4).ok_or_else(invalid)?;
    if !(1..=max).contains(&body.len()) || header != (body.len() as u32).to_be_bytes() {
        return Err(invalid());
    }
    Ok(())
}

fn eof(stream: &mut UnixStream, by: Instant) -> io::Result<()> {
    loop {
        check(by)?;
        match stream.read(&mut [0]) {
            Ok(0) => return Ok(()),
            Ok(_) => return Err(invalid()),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                sys::poll(&mut [sys::interest(stream, libc::POLLIN)], Some(by))?;
            }
            Err(e) => return Err(e),
        }
    }
}

// A hook can itself inherit non-CLOEXEC harness descriptors. Mark them in
// the forked child only, leaving Command's exec-error pipe intact until exec.
#[allow(unsafe_code)]
fn isolate(command: &mut Command) -> io::Result<()> {
    use std::os::unix::process::CommandExt;
    // The dedicated hook has no concurrent fd producers. Its deadline thread
    // creates none. Command's own descriptors already have CLOEXEC.
    let mut inherited = Vec::new();
    for entry in std::fs::read_dir("/dev/fd")? {
        let fd: i32 = entry?
            .file_name()
            .to_str()
            .and_then(|s| s.parse().ok())
            .ok_or_else(invalid)?;
        if fd > 2 {
            inherited.push(fd);
        }
    }
    // SAFETY: only async-signal-safe fcntl in the forked child. No allocation,
    // locks or mutation of shared open file descriptions. The directory fd and
    // remapped stdio sources may already be closed.
    unsafe {
        command.pre_exec(move || {
            for &fd in &inherited {
                if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) < 0 {
                    let err = io::Error::last_os_error();
                    if err.raw_os_error() != Some(libc::EBADF) {
                        return Err(err);
                    }
                }
            }
            Ok(())
        });
    }
    Ok(())
}

#[cfg(all(test, feature = "daemon-allocator"))]
use crate::socket;
#[cfg(all(test, feature = "daemon-allocator"))]
#[path = "../../tests/pair/fixture.rs"]
mod fixture;
