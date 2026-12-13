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
    let read = || Reading::read(scratch, env.root(), at, deadline);
    StopCheck::prepare(scratch, env, at, deadline, read()?)?
        .apply(false, read, write)
        .map(|r| r.decision())
}

/// The comparison spans Git, not the owner's admission. Keep the original file
/// descriptor, but no flock, temp, SQL transaction or lifetime during Git.
pub(crate) struct StopCheck<'a> {
    scratch: &'a Scratch,
    root: String,
    at: i64,
    deadline: Instant,
    prior: Reading,
    print: Option<String>,
}

/// Comparison evidence only. Revalidate under the ultimate admission.
pub(crate) struct Evidence(Reading);

impl Evidence {
    pub(crate) fn decision(&self) -> Decision {
        self.0.decision()
    }

    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn verify(
        &self,
        scratch: &Scratch,
        root: &Path,
        now: i64,
        end: Instant,
    ) -> io::Result<Decision> {
        if !self.0.same(&Reading::validated(scratch, root, now, end)?)? {
            return Err(io::Error::other("preflight evidence changed"));
        }
        Ok(self.0.decision())
    }
}

impl<'a> StopCheck<'a> {
    fn prepare(
        scratch: &'a Scratch,
        env: &WorktreeEnv,
        at: i64,
        deadline: Instant,
        prior: Reading,
    ) -> io::Result<Self> {
        let root = env
            .root()
            .to_str()
            .ok_or(io::ErrorKind::InvalidInput)?
            .into();
        let print = if prior.decision() == (Decision::Stopped { until_start: false }) {
            tree_print(scratch, env, deadline)
        } else {
            None
        };
        Ok(Self {
            scratch,
            root,
            at,
            deadline,
            prior,
            print,
        })
    }

    pub(crate) fn validated(
        scratch: &'a Scratch,
        env: &WorktreeEnv,
        at: i64,
        deadline: Instant,
    ) -> io::Result<Self> {
        Self::prepare(
            scratch,
            env,
            at,
            deadline,
            Reading::validated(scratch, env.root(), at, deadline)?,
        )
    }

    pub(crate) fn finish(
        self,
        strict: bool,
        write: impl FnOnce(LegacyChange) -> io::Result<bool>,
    ) -> io::Result<Evidence> {
        let (scratch, root, at, deadline) =
            (self.scratch, self.root.clone(), self.at, self.deadline);
        self.apply(
            strict,
            || Reading::validated(scratch, Path::new(&root), at, deadline),
            write,
        )
        .map(Evidence)
    }

    fn apply(
        self,
        strict: bool,
        read: impl Fn() -> io::Result<Reading>,
        write: impl FnOnce(LegacyChange) -> io::Result<bool>,
    ) -> io::Result<Reading> {
        let Self {
            scratch,
            root,
            at,
            deadline,
            prior,
            print,
        } = self;
        let id = worktree_id(&root);
        let moved = |latest| {
            if strict {
                Err(io::Error::other("preflight compare lost"))
            } else {
                Ok(latest)
            }
        };
        let ordinary = Decision::Stopped { until_start: false };
        if prior.decision() != ordinary {
            return Ok(prior);
        }
        let mut expected = prior.state.clone();
        let mark = prior.mark().ok_or(io::ErrorKind::InvalidData)?;
        // Lock only after Git returns. Compare the named inode after locking,
        // even for a failed or equal print: a newer stop or start wins.
        if let Some(file) = &prior.file {
            file.lock()?;
        }
        let now = read()?;
        if now.decision() != ordinary || !prior.same(&now)? {
            return moved(now);
        }
        let Some(tree) = print.filter(|p| Some(p) != mark.tree.as_ref()) else {
            return Ok(now);
        };
        let save = mark
            .tree
            .is_none()
            .then(|| squeal_json::to_string(&object! {"at"=>mark.at,"tree"=>&tree}));
        // File takes precedence. Clear its shadow only if it too is the exact
        // observed legacy row. Never remove the file on an uncertain SQL result.
        if prior.state.digest.is_some() && (prior.file.is_none() || save.is_none()) {
            let changed = write(LegacyChange {
                db: scratch.database(StoreKind::Main)?,
                root,
                id: id.clone(),
                prior: prior.state.clone(),
                shadow: prior.file.is_some(),
                at,
                deadline,
                replacement: save.clone(),
            })?;
            let latest = read()?;
            if strict {
                expected.digest = save
                    .as_ref()
                    .map(|s| squeal_keys::digest::sha256(&[s.as_bytes()]));
                if !changed || latest.state != expected {
                    return moved(latest);
                }
            }
            let (Some(original), Some(named)) = (&prior.file, &latest.file) else {
                return if prior.file.is_none() && latest.file.is_none() {
                    Ok(latest)
                } else {
                    moved(latest)
                };
            };
            if !changed
                || latest.state.digest.is_some()
                || latest.state.row != prior.state.row
                || latest.state.beat != prior.state.beat
                || latest.decision() != ordinary
                || !original.same(named)?
            {
                return moved(latest);
            }
        }
        let file = prior.file.as_ref().ok_or(io::ErrorKind::InvalidData)?;
        file::Slot::new(scratch, &id).change(file, save.as_deref())?;
        // A replacement or a newly exposed legacy mark must still win.
        let latest = read()?;
        if strict
            && (latest.state != expected
                || match (&latest.file, save) {
                    (None, None) => false,
                    (Some(new), Some(_)) => {
                        new.mark.at != mark.at
                            || new.mark.until
                            || new.mark.tree.as_ref() != Some(&tree)
                    }
                    _ => true,
                })
        {
            return moved(latest);
        }
        Ok(latest)
    }
}

/// Bounded, child-capable operations on explicit, trusted session inputs.
/// Do not use inside an owner call. Unlike 114, each runs outside admission,
/// lifetime, SQL and registry locks. Only the legacy callback acquires a writer.
pub struct Git<'a> {
    pub scratch: &'a Scratch,
    pub settings: &'a Settings,
}
