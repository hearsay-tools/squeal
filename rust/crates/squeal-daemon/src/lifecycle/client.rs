use super::{Forget, Owner, timely};
use crate::{
    consumers,
    launch::ServerGuard,
    scratch::Scratch,
    socket::{self, Refusal, Request},
    writer::Writers,
};
use squeal_hooks::{Hook, Lifecycle, LifecycleReply};
use std::{
    io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

type Reply = Result<LifecycleReply, Refusal>;

/// One mutation at most. Only probes and nonblocking guard acquisition may repeat.
/// `offline` is the trusted service handler, not a hook-supplied callback. The
/// caller can now ensure after open, even on failure. End never needs ensure.
pub fn call(
    scratch: &Scratch,
    root: &Path,
    hook: Hook<Lifecycle>,
    deadline: Instant,
    forget: Forget,
    offline: impl FnOnce(&Owner, PathBuf, Hook<Lifecycle>, Instant) -> Reply,
) -> io::Result<Reply> {
    scratch.validate_root(root)?;
    let mut guard = loop {
        match socket::ping(scratch, deadline) {
            Ok(owner) if owner.lifecycle == socket::Lifecycle::Ready => {
                let request = Request::HookLifecycle {
                    root: root.into(),
                    hook,
                };
                return match socket::call(scratch, &owner, &request, deadline)? {
                    Ok(value) => LifecycleReply::decode(&value)
                        .map(Ok)
                        .map_err(|_| io::ErrorKind::InvalidData.into()),
                    Err(refusal) => Ok(Err(refusal)),
                };
            }
            Ok(_) => {} // Starting or stopping, never a reason to take over.
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) =>
            {
                match ServerGuard::acquire(scratch) {
                    Ok(guard) => break guard,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    Err(e) => return Err(e),
                }
            }
            Err(e) => return Err(e),
        }
        thread::sleep(
            Duration::from_millis(5).min(deadline.saturating_duration_since(Instant::now())),
        );
    };
    socket::lifecycle_once(
        scratch,
        &mut guard,
        root,
        hook,
        deadline,
        |root, hook, end| {
            if !consumers::has_store(scratch).map_err(|_| Refusal::Failed)? {
                return Ok(LifecycleReply::Miss);
            }
            timely(end)?;
            let writers = Writers::open(scratch).map_err(|_| Refusal::Failed)?;
            let owner = Owner::new(scratch, &writers, forget);
            let result = timely(end).and_then(|_| offline(&owner, root, hook, end));
            writers.close().map_err(|_| Refusal::Failed)?;
            result
        },
    )
}
