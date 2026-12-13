//! Register only for ensuring events. For existing-only calls, Register(None)
//! would create an engine and Register(Some(id)) could replace one.
use super::fixture::Root;
use squeal_daemon::{
    VERSION,
    invocation::Binding,
    launch::{self, Launch},
    socket::{self, Lifecycle, Pong, Request},
};
use squeal_hooks::shell::Fault;
use squeal_json::Value;
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    io,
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

fn binding(root: &Root, owner: Pong, data: &Value) -> Result<Binding, Fault> {
    let id = data["registration"].as_str().ok_or(MISS)?;
    if id.len() != 32 || !id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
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
            Err(e)
                if self.0.is_none()
                    && matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) =>
            {
                return Ok(None);
            }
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
