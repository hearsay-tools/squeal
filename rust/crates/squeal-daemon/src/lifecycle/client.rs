use super::{Fence, Forget, Open, OpenPrior, OpenTarget, Owner, Scope, timely};
use crate::{
    consumers, context,
    hook_presence::History,
    hook_registration,
    launch::ServerGuard,
    scratch::Scratch,
    socket::{self, OpenCheck, Pong, Refusal, Request, Settings},
    waiter_lock,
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
    dispatch(
        scratch,
        request,
        Target::Lookup,
        deadline,
        forget,
        |owner, _, req, end| match req {
            Request::HookLifecycle { root, hook } => offline(owner, root, hook, end),
            _ => Err(Refusal::Invalid),
        },
    )
    .map(|(_, result)| result)
}

impl OpenPrior {
    /// First observation on an initialized Main. Never repeat after Preflight.
    pub fn observe<T>(scratch: &Scratch, settings: &Settings, hook: &Hook<T>) -> io::Result<Self> {
        scratch.validate_root(&settings.root)?;
        let key = settings.open_key(hook)?;
        crate::writer::snapshot(scratch, squeal_store::StoreKind::Main, |tx| {
            Self::capture(tx, &key, key.resolve(tx)?.as_ref(), hook.harness)
        })
    }
}

/// Native tag 11, after separate preflight and before any allowed ensure.
/// Pass the pinned Ready greeting, or None only after initial absence. Never
/// reselect a successor or infer launch permission from the seed or an error.
pub fn open_seeded(
    scratch: &Scratch,
    settings: &Settings,
    expected: Option<&Pong>,
    check: Box<OpenCheck>,
    hook: Hook<Lifecycle>,
    deadline: Instant,
) -> io::Result<(Option<Pong>, Reply)> {
    settings.check_size()?;
    if expected.is_none() && !matches!(check.target(), OpenTarget::Inactive { history: None }) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let original = match &check.prior {
        OpenPrior::Present(p) => Some(p.generation.clone()),
        OpenPrior::Absent(..) => None,
    };
    let keep = hook.allows_kept() && original.is_some();
    let request = Request::HookOpen {
        settings: settings.clone(),
        check,
        hook,
    };
    let (owner, reply) = dispatch(
        scratch,
        request,
        Target::Selected(expected),
        deadline,
        context::forget,
        |owner, guard, req, end| match req {
            Request::HookOpen {
                settings,
                hook,
                check,
            } => open_offline_checked(
                owner,
                guard,
                &settings,
                &hook,
                check.target(),
                &check.prior,
                end,
            ),
            _ => Err(Refusal::Invalid),
        },
    )?;
    // A compact may keep only the original generation. A fresh registration
    // must not hand the old generation back as this call's replacement.
    match &reply {
        Ok(LifecycleReply::Kept(g)) if !keep || original.as_ref() != Some(g) => {
            Err(io::ErrorKind::InvalidData.into())
        }
        Ok(LifecycleReply::Opened(g)) if keep || original.as_ref() == Some(g) => {
            Err(io::ErrorKind::InvalidData.into())
        }
        _ => Ok((owner, reply)),
    }
}

enum Target<'a> {
    Lookup,
    Selected(Option<&'a Pong>),
}

fn dispatch(
    scratch: &Scratch,
    request: Request,
    target: Target<'_>,
    deadline: Instant,
    forget: Forget,
    offline: impl FnOnce(&Owner, &ServerGuard, Request, Instant) -> Reply,
) -> io::Result<(Option<Pong>, Reply)> {
    scratch.validate_root(request.hook_root().ok_or(io::ErrorKind::InvalidInput)?)?;
    let remote = |owner: Pong| {
        if owner.lifecycle != socket::Lifecycle::Ready {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let result = match socket::call(scratch, &owner, &request, deadline)? {
            Ok(value) => {
                Ok(LifecycleReply::decode(&value).map_err(|_| io::ErrorKind::InvalidData)?)
            }
            Err(refusal) => Err(refusal),
        };
        Ok((Some(owner), result))
    };
    if let Target::Selected(Some(owner)) = target {
        return remote(owner.clone());
    }
    let mut guard = loop {
        match socket::ping(scratch, deadline) {
            Ok(owner) if owner.lifecycle == socket::Lifecycle::Ready => return remote(owner),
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
        if matches!(target, Target::Selected(_)) {
            return Err(io::ErrorKind::WouldBlock.into());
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
        |guard, request, end| {
            if !consumers::has_store(scratch).map_err(|_| Refusal::Failed)? {
                return Ok(LifecycleReply::Miss);
            }
            timely(end)?;
            let writers = Writers::open(scratch).map_err(|_| Refusal::Failed)?;
            let owner = Owner::new(scratch, &writers, forget);
            let result = timely(end).and_then(|_| offline(&owner, guard, request, end));
            writers.close().map_err(|_| Refusal::Failed)?;
            result
        },
    )?;
    Ok((None, result))
}

fn now() -> Result<i64, Refusal> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| d.as_millis().try_into().ok())
        .ok_or(Refusal::Failed)
}

// The original owner stays pinned throughout. Check the non-SQL evidence
// again after lifecycle waits; the writer separately checks Main at read.
struct Checked<'a, F> {
    fence: &'a mut F,
    history: &'a History<'a>,
}

/// Recheck the original history before and after the lifecycle drain and
/// before binding. Also carry its MainGuard into the registration job.
pub(crate) fn checked<'a>(fence: &'a mut impl Fence, history: &'a History<'a>) -> impl Fence + 'a {
    Checked { fence, history }
}

impl<F: Fence> Checked<'_, F> {
    fn recheck(&self) -> Result<(), Refusal> {
        self.history
            .recheck(now()?)
            .map_err(|_| Refusal::Unavailable)
    }
}

impl<F: Fence> Fence for Checked<'_, F> {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, end: Instant) -> Result<(), Refusal> {
        self.recheck()?;
        self.fence.revoke_and_drain(scope, end)?;
        self.recheck()
    }

    fn bind(&mut self, pin: &consumers::Pin) -> Result<(), Refusal> {
        self.recheck()?;
        self.fence.bind(pin)
    }

    fn departed(&mut self, pins: &[consumers::Pin]) -> Result<(), Refusal> {
        self.fence.departed(pins)
    }
}

/// Inside the validated private tag 11 callback only, under exclusive lifetime.
/// Never take over an engine or a peer's history epoch. Supply the original
/// literal settings and hook; the private owner has no registry to restore them.
pub fn open_offline_checked(
    owner: &Owner,
    guard: &ServerGuard,
    settings: &Settings,
    hook: &Hook<Lifecycle>,
    target: OpenTarget<'_>,
    prior: &OpenPrior,
    end: Instant,
) -> Reply {
    if !matches!(target, OpenTarget::Inactive { history: None }) {
        return Err(Refusal::Conflict);
    }
    settings.check_size().map_err(|_| Refusal::Invalid)?;
    let scratch = &owner.scratch;
    open_inactive(
        owner,
        &mut waiter_lock::Offline(scratch),
        settings,
        Open::Checked(hook, prior),
        end,
        |at| History::private(scratch, &settings.root, guard, at, end),
    )
}

/// Tag 11 only. The caller excludes engine transitions or holds exclusive
/// lifetime. A seed is consumer grace, not evidence that launch took place.
pub(crate) fn open_inactive<'a, 'h>(
    owner: &Owner,
    fence: &mut impl Fence,
    settings: &Settings,
    op: impl Into<Open<'h>>,
    deadline: Instant,
    observe: impl FnOnce(i64) -> io::Result<History<'a>>,
) -> Reply {
    let scratch = &owner.scratch;
    let at = now()?;
    let history = observe(at).map_err(|_| Refusal::Unavailable)?;
    hook_registration::before_engine(scratch, settings, |env| {
        let presence = history.seed().map_err(|_| Refusal::Unavailable)?;
        let guard = history.main_guard().map_err(|_| Refusal::Unavailable)?;
        hook_registration::request(
            owner,
            &mut checked(fence, &history),
            op,
            at,
            hook_registration::Inputs {
                scratch,
                env,
                presence,
            },
            Some(guard),
            deadline,
        )
    })
}
