//! Single-flight startup of a development clone daemon. See NOTES.md.
mod guard;
mod spawn;

pub use guard::ServerGuard;
pub use spawn::{Launch, Mode};

use crate::{VERSION, scratch::Scratch};
use std::fs::File;
use std::io::{self, ErrorKind};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifecycle {
    Starting,
    Ready,
    Stopping,
}

#[derive(Debug, Clone)]
pub struct Ping {
    pub version: String,
    pub clone_id: String,
    pub incarnation: String,
    pub lifecycle: Lifecycle,
}

#[derive(Debug)]
pub struct Ready {
    pub incarnation: String,
    /// The launch this caller performed. None on join. This is not a claim
    /// about the cgroup of a replacement observed later.
    pub launched: Option<Mode>,
}

/// `probe` must honor the supplied absolute deadline. Only a missing socket or
/// connection refused means absence. All other errors fail closed.
pub fn ensure(
    scratch: &Scratch,
    launch: &Launch,
    deadline: Instant,
    mut probe: impl FnMut(&Scratch, Instant) -> io::Result<Ping>,
) -> io::Result<Ready> {
    let deadline = deadline.min(Instant::now() + Duration::from_secs(30));
    let mut child: Option<(spawn::Started, File)> = None;
    loop {
        let mut observed = observe(scratch, deadline, &mut probe)?;
        if observed.is_none()
            && child.is_none()
            && let Some(claim) = available(guard::exclusive(&scratch.launch_lock()?))?
        {
            // Registration may have finished between the first observation
            // and the claim. A live socket beats any prior stopping ping.
            observed = observe(scratch, deadline, &mut probe)?;
            if observed.is_none()
                && let Some(lifetime) = available(guard::exclusive(&scratch.lifetime_lock()?))?
            {
                // Hold the launch claim through readiness. Only the lifetime
                // descriptor crosses exec, so even launcher death is safe.
                child = Some((launch.start(lifetime, deadline)?, claim));
            }
        }
        if let Some(Ping {
            lifecycle: Lifecycle::Ready,
            incarnation,
            ..
        }) = observed
        {
            return Ok(Ready {
                incarnation,
                launched: child.map(|(c, _)| c.mode),
            });
        }
        if observed.is_none()
            && let Some((started, _)) = &child
        {
            started.check()?;
        }
        thread::sleep(remaining(deadline)?.min(Duration::from_millis(10)));
    }
}

fn available(lock: io::Result<File>) -> io::Result<Option<File>> {
    match lock {
        Ok(file) => Ok(Some(file)),
        Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(None),
        Err(e) => Err(e),
    }
}

fn observe(
    scratch: &Scratch,
    deadline: Instant,
    probe: &mut impl FnMut(&Scratch, Instant) -> io::Result<Ping>,
) -> io::Result<Option<Ping>> {
    remaining(deadline)?;
    let result = probe(scratch, deadline);
    remaining(deadline)?;
    match result {
        Ok(p)
            if p.version == VERSION
                && p.clone_id == scratch.clone_id()
                && !p.incarnation.is_empty() =>
        {
            Ok(Some(p))
        }
        Ok(_) => Err(io::Error::new(
            ErrorKind::InvalidData,
            "wrong daemon version, clone or incarnation",
        )),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .ok_or_else(|| io::Error::new(ErrorKind::TimedOut, "clone daemon did not become ready"))
}
