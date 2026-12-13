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
    socket::{self, Lifecycle, Pong, Request},
};
use squeal_hooks::shell::Fault;
use squeal_json::Value;
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    fs::{File, OpenOptions},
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

fn hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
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

/// The waiter's first caller can race a registration that precedes ensure.
/// Only absence permits another observation. Retain even a Starting greeting.
#[derive(Default)]
pub(super) struct Existing(Option<Pong>);
impl Existing {
    pub fn lookup(&mut self, root: &Root, by: Instant) -> Result<Option<Binding>, Fault> {
        let end = by.min(Instant::now() + Duration::from_secs(2));
        let owner = match socket::ping(&root.scratch, end) {
            Ok(owner) => owner,
            Err(e) if self.0.is_none() && missing(&e) => return Ok(None),
            Err(_) => return Err(MISS),
        };
        if self
            .0
            .as_ref()
            .is_some_and(|p| p.incarnation != owner.incarnation)
        {
            return Err(MISS);
        }
        match owner.lifecycle {
            Lifecycle::Stopping => return Err(MISS),
            Lifecycle::Starting => {
                self.0 = Some(owner);
                return Ok(None);
            }
            Lifecycle::Ready => self.0 = Some(owner.clone()),
        }
        let stats = send(root, &owner, Request::Stats, end)?;
        if stats["server"].as_str() != Some(&owner.incarnation) {
            return Err(MISS);
        }
        let id = worktree_id_of_real_path(root.settings.root.to_str().ok_or(MISS)?);
        let mut rows = stats["roots"]
            .as_array()
            .ok_or(MISS)?
            .iter()
            .filter(|v| v["worktree"].as_str() == Some(&id));
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err(MISS);
        }
        match row["phase"].as_str() {
            Some("active") => binding(root, owner, row).map(Some),
            Some("starting") if row["registration"].is_null() => Ok(None),
            _ => Err(MISS),
        }
    }
}

/// One invocation, including prelude, Open and admission. Unlike Existing's
/// waiter grace, a transition is a refusal, never an inactive route. Drop on
/// any error. No discovery once the exchange owns its controls.
#[cfg_attr(not(test), allow(dead_code))] // 032-178 provider join
pub(super) struct Selection<'a> {
    root: &'a Root,
    dev: &'a Path,
    deadline: Instant,
    owner: Option<Pong>,
    engine: Option<String>,
}

#[cfg_attr(not(test), allow(dead_code))] // 032-178 provider join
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

    pub fn lookup(&mut self) -> Result<(Client, Option<String>), Fault> {
        let end = self.deadline.min(Instant::now() + Duration::from_secs(2));
        let root = self.root;
        let s = &root.scratch;
        s.validate_root(&root.anchor).map_err(|_| MISS)?;
        s.validate_root(&root.settings.root).map_err(|_| MISS)?;
        if self.owner.is_none() {
            match socket::ping(s, end) {
                Ok(p) => self.ensured(&p)?,
                Err(e) if missing(&e) => {
                    // A launch or teardown may hold lifetime without a socket.
                    // ServerGuard would invalidate a suspended private receipt.
                    // Probe only; the private child must recheck under lifetime.
                    let _claim = probe(s.launch_lock())?;
                    let _lifetime = probe(s.lifetime_lock())?;
                }
                Err(_) => return Err(MISS),
            }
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
        if Instant::now() >= end {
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

fn probe(path: io::Result<std::path::PathBuf>) -> Result<File, Fault> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path.map_err(|_| MISS)?)
        .map_err(|_| MISS)?;
    file.try_lock_shared().map_err(|_| MISS)?;
    Ok(file)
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
