use super::{Forget, Owner, timely};
use crate::{
    consumers,
    launch::ServerGuard,
    scratch::Scratch,
    socket::{self, Pong, Refusal, Request, Settings},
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
    let request = Request::HookLifecycle {
        root: root.into(),
        hook,
    };
    dispatch(scratch, request, deadline, forget, offline).map(|(_, result)| result)
}

/// Open a native consumer before ensure, even if this root has no engine.
/// Compare a returned live incarnation with ensure before using the reply.
/// Only the offline owner has no server pin. Never replay a lost response.
pub fn open_with(
    scratch: &Scratch,
    settings: &Settings,
    hook: Hook<Lifecycle>,
    deadline: Instant,
    forget: Forget,
    offline: impl FnOnce(&Owner, PathBuf, Hook<Lifecycle>, Instant) -> Reply,
) -> io::Result<(Option<Pong>, Reply)> {
    settings.check_size()?;
    let request = Request::HookOpen {
        settings: settings.clone(),
        hook,
    };
    dispatch(scratch, request, deadline, forget, offline)
}

fn dispatch(
    scratch: &Scratch,
    request: Request,
    deadline: Instant,
    forget: Forget,
    offline: impl FnOnce(&Owner, PathBuf, Hook<Lifecycle>, Instant) -> Reply,
) -> io::Result<(Option<Pong>, Reply)> {
    scratch.validate_root(request.hook_root().ok_or(io::ErrorKind::InvalidInput)?)?;
    let mut guard = loop {
        match socket::ping(scratch, deadline) {
            Ok(owner) if owner.lifecycle == socket::Lifecycle::Ready => {
                let result =
                    match socket::call(scratch, &owner, &request, deadline)? {
                        Ok(value) => Ok(LifecycleReply::decode(&value)
                            .map_err(|_| io::ErrorKind::InvalidData)?),
                        Err(refusal) => Err(refusal),
                    };
                return Ok((Some(owner), result));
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
    let result = socket::lifecycle_request(
        scratch,
        &mut guard,
        &request,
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
    )?;
    Ok((None, result))
}
