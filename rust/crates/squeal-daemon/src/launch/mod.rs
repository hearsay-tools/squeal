//! Single-flight startup of a clone daemon. See NOTES.md.
mod guard;
mod spawn;
mod witness;

pub use crate::socket::{Lifecycle, Pong as Ping};
pub use guard::{ServerGuard, with_private_entry};
pub use spawn::{Launch, Mode};
#[cfg(feature = "daemon-allocator")]
pub(crate) use witness::Witness;

use crate::{VERSION, scratch::Scratch, socket::lower_hex as hex};
use squeal_json::Value;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::thread;
use std::time::{Duration, Instant};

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
    ensure_inner(scratch, launch, deadline, &mut probe, &mut None)
}

fn ensure_inner(
    scratch: &Scratch,
    launch: &Launch,
    deadline: Instant,
    probe: &mut impl FnMut(&Scratch, Instant) -> io::Result<Ping>,
    child: &mut Option<(spawn::Started, File)>,
) -> io::Result<Ready> {
    let deadline = deadline.min(Instant::now() + Duration::from_secs(30));
    loop {
        let mut observed = observe(scratch, deadline, probe)?;
        if observed.is_none()
            && child.is_none()
            && let Some(claim) = available(guard::exclusive(&scratch.launch_lock()?))?
        {
            // Registration may have finished between the first observation
            // and the claim. A live socket beats any prior stopping ping.
            observed = observe(scratch, deadline, probe)?;
            if observed.is_none()
                && let Some(lifetime) = available(guard::lifetime(scratch))?
            {
                // Hold the launch claim through readiness. Only the lifetime
                // descriptor crosses exec, so even launcher death is safe.
                *child = Some((launch.start(lifetime, deadline)?, claim));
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
                launched: child.as_ref().map(|(c, _)| c.mode),
            });
        }
        if observed.is_none()
            && let Some((started, _)) = child.as_ref()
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

#[cfg(all(test, feature = "daemon-allocator"))]
#[path = "../../tests/launch/entry.rs"]
mod entry;

/// Absence requires a well-formed inventory. A malformed peer might be us.
pub fn registration(stats: &Value, server: &str, id: &str) -> io::Result<Option<String>> {
    if stats["server"].as_str() != Some(server) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut roots = std::collections::HashSet::new();
    let mut engines = std::collections::HashSet::new();
    let mut found = None;
    for row in stats["roots"]
        .as_array()
        .ok_or(io::ErrorKind::InvalidData)?
    {
        let worktree = row["worktree"].as_str().ok_or(io::ErrorKind::InvalidData)?;
        if !hex(worktree, 16) || !roots.insert(worktree) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let phase = row["phase"].as_str().ok_or(io::ErrorKind::InvalidData)?;
        let engine = row.get("registration").ok_or(io::ErrorKind::InvalidData)?;
        if phase == "starting" && engine.is_null() && worktree != id {
            continue;
        }
        let engine = engine.as_str().ok_or(io::ErrorKind::InvalidData)?;
        if !matches!(phase, "active" | "retiring" | "quarantined")
            || !hex(engine, 32)
            || !engines.insert(engine)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if worktree == id {
            if phase != "active" {
                return Err(io::ErrorKind::InvalidData.into());
            }
            found = Some(engine.into());
        }
    }
    Ok(found)
}

/// Start the shipping executable under the same lifetime descriptor or join
/// its existing owner. The child needs only the canonical clone, never a cwd.
pub fn ensure_live(scratch: &Scratch, deadline: Instant) -> io::Result<Ping> {
    match ensure_live_report(scratch, deadline)? {
        LiveLaunch::Ready { owner, .. } => Ok(owner),
        LiveLaunch::Starting { .. } => Err(ErrorKind::TimedOut.into()),
    }
}

/// The public start command distinguishes its own still-starting process
/// from a timed-out join. Only the reaper knows whether that child exited.
pub enum LiveLaunch {
    Ready { owner: Ping, launched: bool },
    Starting { pid: u32 },
}

pub fn ensure_live_report(scratch: &Scratch, deadline: Instant) -> io::Result<LiveLaunch> {
    if !scratch.is_live() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut launch = Launch::new(&std::env::current_exe()?);
    launch.args = vec!["--serve-live-inherited".into(), scratch.common_dir().into()];
    launch.runtime_dir = std::env::var_os("XDG_RUNTIME_DIR");
    launch.bus_address = std::env::var_os("DBUS_SESSION_BUS_ADDRESS");
    let mut child = None;
    let deadline = deadline.min(Instant::now() + Duration::from_secs(30));
    let ready = match ensure_inner(
        scratch,
        &launch,
        deadline,
        &mut crate::socket::ping,
        &mut child,
    ) {
        Err(e) if e.kind() == ErrorKind::TimedOut && Instant::now() >= deadline => {
            if let Some((started, _)) = child {
                started.check()?;
                if let Ok(pid) = started.pid.try_recv() {
                    return Ok(LiveLaunch::Starting { pid });
                }
            }
            return Err(e);
        }
        other => other?,
    };
    Ok(LiveLaunch::Ready {
        launched: ready.launched.is_some(),
        owner: Ping {
            version: VERSION.into(),
            clone_id: scratch.clone_id().into(),
            incarnation: ready.incarnation,
            lifecycle: Lifecycle::Ready,
        },
    })
}
