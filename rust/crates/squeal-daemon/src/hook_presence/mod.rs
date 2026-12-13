//! Per-worktree private hook preflight. No launch, registration or routing.
mod display;
mod file;
mod legacy;
mod tree;

use crate::scratch::Scratch;
pub use display::Ensure;
pub use legacy::LegacyChange;
use squeal_json::{MAX_SAFE_INTEGER, Value, object};
use squeal_keys::{digest::sha256, files::worktree_id};
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::{io, time::Instant};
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
            .filter(|n| *n >= 0)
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
        Ok(same_file && self.state.raw == now.state.raw && self.state.beat == now.state.beat)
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
    if !(0..=MAX_SAFE_INTEGER).contains(&at) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let root = env.root().to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let id = worktree_id(root);
    let slot = file::Slot::new(scratch, &id);
    let read = || -> io::Result<Reading> {
        scratch.validate_root(env.root())?;
        let state = legacy::read(scratch, root, &id, at)?;
        let file = slot.read()?;
        let legacy = state.raw.as_deref().map(Mark::decode).transpose()?;
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(Reading {
            state,
            file,
            legacy,
        })
    };
    let prior = read()?;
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
    if let Some(raw) = &prior.state.raw
        && (prior.file.is_none() || save.is_none())
    {
        let changed = write(LegacyChange {
            db: scratch.database(StoreKind::Main)?,
            root: root.into(),
            id: id.clone(),
            prior: sha256(&[raw.as_bytes()]),
            beat: prior.state.beat,
            at,
            deadline,
            replacement: save.clone(),
        })?;
        let latest = read()?;
        let (Some(original), Some(named)) = (&prior.file, &latest.file) else {
            return Ok(latest.decision());
        };
        if !changed
            || latest.state.raw.is_some()
            || latest.decision() != ordinary
            || !original.same(named)?
        {
            return Ok(latest.decision());
        }
    }
    let file = prior.file.as_ref().ok_or(io::ErrorKind::InvalidData)?;
    slot.change(file, save.as_deref())?;
    // A replacement or a newly exposed legacy mark must still win.
    Ok(read()?.decision())
}
