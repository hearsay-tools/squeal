//! Per-worktree private hook preflight. No launch, registration or routing.
mod display;
mod file;
mod history;
mod legacy;
mod tree;

use crate::{scratch::Scratch, socket::Settings};
pub use display::Ensure;
pub use history::History;
pub use legacy::{LegacyChange, MainGuard};
use squeal_json::{MAX_SAFE_INTEGER, Value, object};
use squeal_keys::files::worktree_id;
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::{io, path::Path, time::Instant};
pub use tree::tree_print;

/// Only Open permits a separate launch check. Fresh does not establish
/// service availability, and Stopped still admits consumer work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Open,
    Fresh,
    Stopped { until_start: bool },
}

struct Mark {
    at: i64,
    tree: Option<String>,
    until: bool,
}

impl Mark {
    fn decode(raw: &str) -> io::Result<Self> {
        let value = squeal_json::parse(raw).map_err(|_| io::ErrorKind::InvalidData)?;
        let at = value["at"]
            .as_i64()
            .filter(|n| (0..=MAX_SAFE_INTEGER).contains(n))
            .ok_or(io::ErrorKind::InvalidData)?;
        let tree = match &value["tree"] {
            Value::Null => None,
            v => Some(v.as_str().ok_or(io::ErrorKind::InvalidData)?.to_owned()),
        };
        let until = match value.get("untilStart") {
            None => false,
            Some(v) => v.as_bool().ok_or(io::ErrorKind::InvalidData)?,
        };
        Ok(Self { at, tree, until })
    }
}

struct Reading {
    state: legacy::State,
    file: Option<file::Held>,
    legacy: Option<Mark>,
}
impl Reading {
    fn read(scratch: &Scratch, path: &Path, at: i64, deadline: Instant) -> io::Result<Self> {
        if !(0..=MAX_SAFE_INTEGER).contains(&at) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        scratch.validate_root(path)?;
        let root = path.to_str().ok_or(io::ErrorKind::InvalidInput)?;
        let id = worktree_id(root);
        let (state, raw) = legacy::read(scratch, root, &id, at)?;
        let file = file::Slot::new(scratch, &id).read()?;
        let legacy = raw.as_deref().map(Mark::decode).transpose()?;
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(Reading {
            state,
            file,
            legacy,
        })
    }

    fn mark(&self) -> Option<&Mark> {
        self.file.as_ref().map(|f| &f.mark).or(self.legacy.as_ref())
    }
    fn decision(&self) -> Decision {
        if self.state.fresh {
            return Decision::Fresh;
        }
        if let Some(mark) = self.mark()
            && (mark.until || self.state.beat.is_none_or(|beat| beat <= mark.at))
        {
            return Decision::Stopped {
                until_start: mark.until,
            };
        }
        Decision::Open
    }
    fn same(&self, now: &Self) -> io::Result<bool> {
        let same_file = match (&self.file, &now.file) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same(b)?,
            _ => false,
        };
        Ok(same_file && self.state == now.state)
    }
}

/// Check the retained, canonical root before ensure. Run outside SQL, lifetime
/// and registry locks. Never use an error as permission to launch or join.
pub fn preflight(
    scratch: &Scratch,
    env: &WorktreeEnv,
    at: i64,
    deadline: Instant,
    write: impl FnOnce(LegacyChange) -> io::Result<bool>,
) -> io::Result<Decision> {
    check_stop(scratch, env, at, deadline, write, || {
        Reading::read(scratch, env.root(), at, deadline)
    })
}

// The 130 launch check requires only heartbeat timing. The owner-side
// history path must also reject unsupported evidence before a file mutation.
pub(crate) fn history_preflight(
    scratch: &Scratch,
    env: &WorktreeEnv,
    at: i64,
    deadline: Instant,
    write: impl FnOnce(LegacyChange) -> io::Result<bool>,
) -> io::Result<Decision> {
    check_stop(scratch, env, at, deadline, write, || {
        Reading::validated(scratch, env.root(), at, deadline)
    })
}

fn check_stop(
    scratch: &Scratch,
    env: &WorktreeEnv,
    at: i64,
    deadline: Instant,
    write: impl FnOnce(LegacyChange) -> io::Result<bool>,
    read: impl Fn() -> io::Result<Reading>,
) -> io::Result<Decision> {
    let prior = read()?;
    let root = env.root().to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let id = worktree_id(root);
    let ordinary = Decision::Stopped { until_start: false };
    if prior.decision() != ordinary {
        return Ok(prior.decision());
    }
    let mark = prior.mark().ok_or(io::ErrorKind::InvalidData)?;
    let print = tree_print(scratch, env, deadline);
    // Lock only after Git returns. Compare the named inode after locking,
    // even for a failed or equal print: a newer stop or start wins.
    if let Some(file) = &prior.file {
        file.lock()?;
    }
    let now = read()?;
    if now.decision() != ordinary || !prior.same(&now)? {
        return Ok(now.decision());
    }
    let Some(tree) = print.filter(|p| Some(p) != mark.tree.as_ref()) else {
        return Ok(ordinary);
    };
    let save = mark
        .tree
        .is_none()
        .then(|| squeal_json::to_string(&object! {"at"=>mark.at,"tree"=>tree}));
    // File takes precedence. Clear its shadow only if it too is the exact
    // observed legacy row. Never remove the file on an uncertain SQL result.
    if prior.state.digest.is_some() && (prior.file.is_none() || save.is_none()) {
        let changed = write(LegacyChange {
            db: scratch.database(StoreKind::Main)?,
            root: root.into(),
            id: id.clone(),
            prior: prior.state.clone(),
            shadow: prior.file.is_some(),
            at,
            deadline,
            replacement: save.clone(),
        })?;
        let latest = read()?;
        let (Some(original), Some(named)) = (&prior.file, &latest.file) else {
            return Ok(latest.decision());
        };
        if !changed
            || latest.state.digest.is_some()
            || latest.state.row != prior.state.row
            || latest.state.beat != prior.state.beat
            || latest.decision() != ordinary
            || !original.same(named)?
        {
            return Ok(latest.decision());
        }
    }
    let file = prior.file.as_ref().ok_or(io::ErrorKind::InvalidData)?;
    file::Slot::new(scratch, &id).change(file, save.as_deref())?;
    // A replacement or a newly exposed legacy mark must still win.
    Ok(read()?.decision())
}

/// Bounded, child-capable operations on explicit, trusted session inputs.
/// Do not use inside an owner call. Unlike 114, each runs outside admission,
/// lifetime, SQL and registry locks. Only the legacy callback acquires a writer.
pub struct Git<'a> {
    pub scratch: &'a Scratch,
    pub settings: &'a Settings,
}
