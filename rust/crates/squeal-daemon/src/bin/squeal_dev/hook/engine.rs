//! Register only for ensuring events. For existing-only calls, Register(None)
//! would create an engine and Register(Some(id)) could replace one.
use super::fixture::Root;
use squeal_daemon::{
    VERSION,
    invocation::{
        Binding,
        native::{Client, Target},
    },
    launch::{self, Launch},
    socket::{self, Lifecycle, Pong, Request, lower_hex as hex},
};
use squeal_hooks::shell::Fault;
use squeal_json::Value;
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    fs::{File, OpenOptions, TryLockError},
    io,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    time::{Duration, Instant},
};

pub(super) const MISS: Fault = Fault("hook unavailable");

fn send(root: &Root, owner: &Pong, request: Request, end: Instant) -> Result<Value, Fault> {
    root.scratch
        .validate_root(&root.settings.root)
        .map_err(|_| MISS)?;
    socket::call(&root.scratch, owner, &request, end)
        .map_err(|_| MISS)?
        .map_err(|_| MISS)
}

fn missing(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    )
}

fn binding(root: &Root, owner: Pong, data: &Value) -> Result<Binding, Fault> {
    let id = data["registration"].as_str().ok_or(MISS)?;
    if !hex(id, 32) {
        return Err(MISS);
    }
    Ok(Binding {
        scratch: root.scratch.clone(),
        owner,
        registration: id.into(),
        generation: None,
        kept: false,
    })
}

pub(super) fn ensure(root: &Root, program: &Path, end: Instant) -> Result<Pong, Fault> {
    let s = &root.scratch;
    s.validate_root(&root.anchor).map_err(|_| MISS)?;
    s.validate_root(&root.settings.root).map_err(|_| MISS)?;
    let mut launch = Launch::new(program);
    launch.args = vec!["serve-inherited".into(), root.anchor.clone().into()];
    let ready = launch::ensure(s, &launch, end, socket::ping).map_err(|_| MISS)?;
    Ok(Pong {
        version: VERSION.into(),
        clone_id: s.clone_id().into(),
        incarnation: ready.incarnation,
        lifecycle: Lifecycle::Ready,
    })
}

pub(super) fn join(root: &Root, owner: Pong, end: Instant) -> Result<Binding, Fault> {
    let request = Request::Register {
        settings: root.settings.clone(),
        replace: None,
    };
    let value = send(root, &owner, request, end)?;
    binding(root, owner, &value)
}

/// One invocation, including prelude, Open and admission. A transition
/// is a refusal, never an inactive route. Drop on
/// any error. No discovery once the exchange owns its controls.
pub(super) struct Selection<'a> {
    root: &'a Root,
    dev: &'a Path,
    deadline: Instant,
    owner: Option<Pong>,
    engine: Option<String>,
}

impl<'a> Selection<'a> {
    pub fn new(root: &'a Root, dev: &'a Path, deadline: Instant) -> Self {
        Self {
            root,
            dev,
            deadline,
            owner: None,
            engine: None,
        }
    }

    /// When pinned, send HookOpen directly to this owner. Never rediscover
    /// via lifecycle dispatch or launch::ensure after observing a service.
    pub fn owner(&self) -> Option<&Pong> {
        self.owner.as_ref()
    }

    pub fn opened(&mut self, owner: Option<&Pong>) -> Result<(), Fault> {
        match owner {
            Some(p) => self.ensured(p),
            None if self.owner.is_none() && Instant::now() < self.deadline => Ok(()),
            None => Err(MISS),
        }
    }

    pub fn ensured(&mut self, p: &Pong) -> Result<(), Fault> {
        if Instant::now() >= self.deadline
            || p.lifecycle != Lifecycle::Ready
            || p.version != VERSION
            || p.clone_id != self.root.scratch.clone_id()
            || !hex(&p.incarnation, 32)
            || self.owner().is_some_and(|prior| prior != p)
        {
            return Err(MISS);
        }
        self.owner = Some(p.clone());
        Ok(())
    }

    /// Record the result of the caller's explicit join for this root only.
    pub fn registered(&mut self, binding: &Binding) -> Result<(), Fault> {
        if Instant::now() >= self.deadline
            || binding.scratch.clone_id() != self.root.scratch.clone_id()
            || self.owner() != Some(&binding.owner)
            || !hex(&binding.registration, 32)
        {
            return Err(MISS);
        }
        self.pin(Some(binding.registration.clone()))
    }

    fn pin(&mut self, engine: Option<String>) -> Result<(), Fault> {
        if self.engine.is_some() && self.engine != engine {
            return Err(MISS);
        }
        self.engine = engine;
        Ok(())
    }

    #[cfg(test)]
    fn lookup(&mut self) -> Result<(Client, Option<String>), Fault> {
        self.lookup_checked(|| false)
    }

    /// Cancellation must not block. No discovery or fallback after a pin.
    pub fn lookup_checked(
        &mut self,
        cancelled: impl FnMut() -> bool,
    ) -> Result<(Client, Option<String>), Fault> {
        self.lookup_with_launch(cancelled, None)
    }

    pub fn lookup_with_launch(
        &mut self,
        mut cancelled: impl FnMut() -> bool,
        after_launch: Option<&AfterLaunch<'_>>,
    ) -> Result<(Client, Option<String>), Fault> {
        let mut end = self.deadline.min(Instant::now() + Duration::from_secs(2));
        if cancelled() || Instant::now() >= end {
            return Err(MISS);
        }
        let root = self.root;
        let s = &root.scratch;
        let validate = || {
            s.validate_root(&root.anchor).map_err(|_| MISS)?;
            s.validate_root(&root.settings.root).map_err(|_| MISS)
        };
        validate()?;
        if self.owner.is_none() {
            match discover(root, after_launch.is_some(), end, &mut cancelled)? {
                Discovery::Ready(p) => self.ensured(&p)?,
                Discovery::Absent => validate()?,
                Discovery::Launching(starting) => {
                    let observe = after_launch.ok_or(MISS)?;
                    let p = ready(root, starting, end, &mut cancelled)?;
                    self.ensured(&p)?;
                    validate()?;
                    observe(&p)?;
                    validate()?;
                    end = self.deadline.min(Instant::now() + Duration::from_secs(2));
                }
            }
        }
        if cancelled() {
            return Err(MISS);
        }
        let target = if let Some(owner) = self.owner.clone() {
            // socket::call checks a fresh Ready greeting against the retained pin.
            let stats = send(root, &owner, Request::Stats, end)?;
            let id = worktree_id_of_real_path(root.settings.root.to_str().ok_or(MISS)?);
            self.pin(registration(&stats, &owner.incarnation, &id)?)?;
            Target::Ready(owner)
        } else {
            Target::Absent
        };
        if cancelled() || Instant::now() >= end {
            return Err(MISS);
        }
        Ok((
            Client {
                scratch: s.clone(),
                settings: root.settings.clone(),
                anchor: root.anchor.clone(),
                dev: self.dev.into(),
                target,
                deadline: self.deadline,
            },
            self.engine.clone(),
        ))
    }
}

type AfterLaunch<'a> = dyn Fn(&Pong) -> Result<(), Fault> + 'a;

enum Discovery {
    Ready(Pong),
    Absent,
    Launching(Option<String>),
}

fn discover(
    root: &Root,
    pending: bool,
    end: Instant,
    cancelled: impl FnMut() -> bool,
) -> Result<Discovery, Fault> {
    let s = &root.scratch;
    let starting = match socket::ping(s, end) {
        Ok(p) if pending && p.lifecycle == Lifecycle::Starting => Some(p.incarnation),
        Ok(p) if p.lifecycle == Lifecycle::Ready => return Ok(Discovery::Ready(p)),
        Err(e) if missing(&e) => None,
        _ => return Err(MISS),
    };
    // Order behind a private issue before either shared probe. Taking
    // lifetime as an owner would invalidate a suspended receipt.
    launch::with_private_entry(s, end, cancelled, |_| {
        let Some(_claim) = probe(&s.launch_lock()?)? else {
            return Ok(Discovery::Launching(starting));
        };
        if starting.is_some() || probe(&s.lifetime_lock()?)?.is_none() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Ok(Discovery::Absent)
    })
    .flatten()
    .map_err(|_| MISS)
}

// Only after a contended launch probe. Once the claim is released, one
// final greeting must prove Ready. There is no private fallback.
fn ready(
    root: &Root,
    mut starting: Option<String>,
    end: Instant,
    mut cancelled: impl FnMut() -> bool,
) -> Result<Pong, Fault> {
    let s = &root.scratch;
    let mut released = false;
    loop {
        if cancelled() || Instant::now() >= end {
            return Err(MISS);
        }
        match socket::ping(s, end) {
            Ok(p) if starting.as_ref().is_some_and(|id| id != &p.incarnation) => return Err(MISS),
            Ok(p) if p.lifecycle == Lifecycle::Ready => return Ok(p),
            Ok(p) if !released && p.lifecycle == Lifecycle::Starting => {
                starting = Some(p.incarnation)
            }
            Err(e) if !released && missing(&e) && starting.is_none() => (),
            _ => return Err(MISS),
        }
        released = probe(&s.launch_lock().map_err(|_| MISS)?)
            .map_err(|_| MISS)?
            .is_some();
        if !released {
            std::thread::sleep(
                end.saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(10)),
            );
        }
    }
}

fn probe(path: &Path) -> io::Result<Option<File>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    match file.try_lock_shared() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

/// Absence requires a well-formed inventory. A malformed peer might be us.
fn registration(stats: &Value, server: &str, id: &str) -> Result<Option<String>, Fault> {
    if stats["server"].as_str() != Some(server) {
        return Err(MISS);
    }
    let mut roots = std::collections::HashSet::new();
    let mut engines = std::collections::HashSet::new();
    let mut found = None;
    for row in stats["roots"].as_array().ok_or(MISS)? {
        let worktree = row["worktree"].as_str().ok_or(MISS)?;
        if !hex(worktree, 16) || !roots.insert(worktree) {
            return Err(MISS);
        }
        let phase = row["phase"].as_str().ok_or(MISS)?;
        let engine = row.get("registration").ok_or(MISS)?;
        if phase == "starting" && engine.is_null() && worktree != id {
            continue;
        }
        let engine = engine.as_str().ok_or(MISS)?;
        if !matches!(phase, "active" | "retiring" | "quarantined")
            || !hex(engine, 32)
            || !engines.insert(engine)
        {
            return Err(MISS);
        }
        if worktree == id {
            if phase != "active" {
                return Err(MISS);
            }
            found = Some(engine.into());
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
