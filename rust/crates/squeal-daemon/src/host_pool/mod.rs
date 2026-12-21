//! The execution-host permit driver (row 032-363): one clone's TS-format
//! permit pools, joining the pure policy (032-359,
//! `squeal_scheduler::capacity::host`) and the file layer (032-360,
//! `squeal_presence::host::pool`). Synchronous and single-owner: it runs on
//! the future host agent thread only. Every call may do file, lock and CPU
//! source I/O, so no planner or scheduler step may call it. No thread, timer,
//! queue, owner or service wiring here. See `NOTES.md`.

pub mod agent;
pub mod cpu;
mod lease;
mod marks;
pub mod runtime;
pub mod settings;
pub mod thread;
mod tiers;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use squeal_json::JsString;
use squeal_presence::host::pool::{PoolDir, PoolError, clear_mark, write_mark};
use squeal_presence::host::{HostEnv, slow_slot_dir};
use squeal_scheduler::capacity::host::{
    Ask, Config, DEFAULT_BACKGROUND_SHARE, EditId, HostCpu, LeaseId, Pool, TreeCpu, Update,
    is_background_share,
};

pub use lease::{Acquired, Claim, Unstage};

/// One registration of a root: a daemon incarnation serving a worktree id.
/// Never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Incarnation(u64);

/// A grant's permits, held from `acquire` until released. Never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Lease(u64);

/// An unleased (edit) tier that states CPU. Never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Edit(u64);

/// A root to register.
pub struct Worktree {
    /// The worktree's own environment (032 D14), never the launcher's:
    /// its `XDG_RUNTIME_DIR` names the pool directory.
    pub env: HostEnv,
    /// The policy settings; `id` is the stored worktree id.
    pub config: Config,
    /// This root's share of the clone's tree and host readings.
    pub tree: Option<Box<dyn TreeCpu + Send>>,
    pub host: Option<Box<dyn HostCpu + Send>>,
}

/// Why a call failed. Busy permits are not a failure: see [`Acquired::Busy`].
#[derive(Debug)]
pub enum Failed {
    /// The incarnation was retired, or never registered.
    Retired,
    /// The pool directory was refused or could not be prepared.
    Dir(PoolError),
    /// The directory now resolves elsewhere than at registration.
    Moved { registered: PathBuf, now: PathBuf },
    /// The marks could not be read.
    Marks(std::io::Error),
    /// A permit failed with something other than busy; what the take held is closed.
    Permits(PoolError),
    /// The mark could not be written: the kept permits are closed and the
    /// policy's wait restored.
    Publish(std::io::Error),
    /// The same worktree id in the same directory is live with other
    /// settings. The live pool is kept; the caller decides.
    Mismatch { live: Box<Config> },
}

/// I/O the driver did, for cadence checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Io {
    pub mark_reads: u64,
    pub mark_writes: u64,
    pub mark_clears: u64,
    pub failed_writes: u64,
    pub takes: u64,
}

struct Root {
    pool: Pool,
    spelled: PathBuf,
    incarnations: BTreeSet<Incarnation>,
    /// Each incarnation's quiet backlog files, stated as one sum.
    quiet: BTreeMap<Incarnation, usize>,
    /// Each incarnation's latest refused demand generation.
    waiting: BTreeMap<Incarnation, u64>,
    /// When the mark file was last written (wall-clock ms); `None` while
    /// cleared or never written.
    written: Option<i64>,
}

struct Group {
    dir: PoolDir,
    roots: BTreeMap<String, Root>,
}

struct Held {
    inc: Incarnation,
    key: (PathBuf, String),
    id: LeaseId,
    /// In take order, lowest index first.
    permits: Vec<squeal_presence::host::pool::Permit>,
    generation: u64,
    ask: Ask,
    claimed: bool,
}

/// One clone's host pools, by resolved directory and worktree id.
pub struct HostPools {
    uid: u32,
    pid: u32,
    wall: Box<dyn Fn() -> i64 + Send>,
    next: u64,
    groups: BTreeMap<PathBuf, Group>,
    incarnations: BTreeMap<Incarnation, (PathBuf, String)>,
    leases: BTreeMap<Lease, Held>,
    edits: BTreeMap<Edit, (Incarnation, EditId)>,
    io: Io,
}

impl HostPools {
    /// `wall` is the wall clock in epoch ms (marks, holder rows, `since`).
    pub fn new(uid: u32, pid: u32, wall: Box<dyn Fn() -> i64 + Send>) -> Self {
        Self {
            uid,
            pid,
            wall,
            next: 0,
            groups: BTreeMap::new(),
            incarnations: BTreeMap::new(),
            leases: BTreeMap::new(),
            edits: BTreeMap::new(),
            io: Io::default(),
        }
    }

    pub fn io(&self) -> Io {
        self.io
    }

    fn serial(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Registers an incarnation of `worktree` in the pool directory its own
    /// environment names. The same id in the same resolved directory joins
    /// the live pool (one mark, one writer) when its settings match; its CPU
    /// sources are then dropped, the live pool's serve both.
    pub fn register(&mut self, worktree: Worktree) -> Result<Incarnation, Failed> {
        self.enter(worktree).map_err(|(_, failed)| failed)
    }

    /// As [`HostPools::register`], but a refused worktree comes back
    /// unconsumed with the reason (`Dir` or `Mismatch`), its CPU sources
    /// included, so the caller can register it again later.
    pub(crate) fn enter(
        &mut self,
        worktree: Worktree,
    ) -> Result<Incarnation, (Box<Worktree>, Failed)> {
        let spelled = slow_slot_dir(&worktree.env, self.uid);
        let dir = match PoolDir::prepare(&spelled, self.uid) {
            Ok(dir) => dir,
            Err(e) => return Err((Box::new(worktree), Failed::Dir(e))),
        };
        let key = dir.path().to_path_buf();
        let id = worktree.config.id.clone();
        if let Some(root) = self.groups.get(&key).and_then(|g| g.roots.get(&id))
            && *root.pool.config() != normal(worktree.config.clone())
        {
            let live = Box::new(root.pool.config().clone());
            return Err((Box::new(worktree), Failed::Mismatch { live }));
        }
        let inc = Incarnation(self.serial());
        let now = (self.wall)();
        let group = self.groups.entry(key.clone()).or_insert_with(|| Group {
            dir,
            roots: BTreeMap::new(),
        });
        let root = group.roots.entry(id.clone()).or_insert_with(|| Root {
            pool: Pool::new(worktree.config, worktree.tree, worktree.host, now),
            spelled,
            incarnations: BTreeSet::new(),
            quiet: BTreeMap::new(),
            waiting: BTreeMap::new(),
            written: None,
        });
        root.incarnations.insert(inc);
        self.incarnations.insert(inc, (key, id));
        Ok(inc)
    }

    /// Ends an incarnation: its leases close, its edits end, its quiet
    /// demand and its waiting demand go. A surviving incarnation of the root
    /// keeps the pool, its mark and its permits; the last one closes the pool
    /// and clears the mark. `false` when already retired.
    pub fn retire(&mut self, inc: Incarnation) -> bool {
        let Some(key) = self.incarnations.get(&inc).cloned() else {
            return false;
        };
        let leases: Vec<Lease> = (self.leases.iter())
            .filter(|(_, h)| h.inc == inc)
            .map(|(l, _)| *l)
            .collect();
        for lease in leases {
            self.release(lease);
        }
        let edits: Vec<Edit> = (self.edits.iter())
            .filter(|(_, (i, _))| *i == inc)
            .map(|(e, _)| *e)
            .collect();
        for edit in edits {
            self.end(edit);
        }
        self.expect_backlog(inc, 0);
        if let Some(generation) = self.root(&key).and_then(|r| r.waiting.get(&inc).copied()) {
            self.withdraw(inc, generation);
        }
        self.incarnations.remove(&inc);
        let now = (self.wall)();
        let (dir, root_id) = key;
        let Some(group) = self.groups.get_mut(&dir) else {
            return true;
        };
        let Some(root) = group.roots.get_mut(&root_id) else {
            return true;
        };
        root.incarnations.remove(&inc);
        if root.incarnations.is_empty() {
            let update = root.pool.close(now);
            apply(
                &mut self.io,
                group.dir.path(),
                &root_id,
                update,
                &mut root.written,
                now,
            );
            group.roots.remove(&root_id);
            if group.roots.is_empty() {
                self.groups.remove(&dir);
            }
        }
        true
    }

    /// The pool directory an incarnation uses, resolved.
    pub fn dir(&self, inc: Incarnation) -> Option<&Path> {
        self.incarnations.get(&inc).map(|(d, _)| d.as_path())
    }

    /// The mark the incarnation's root states now, as written.
    pub fn mark(&self, inc: Incarnation) -> Option<squeal_scheduler::capacity::host::Mark> {
        let key = self.incarnations.get(&inc)?;
        self.root(key)?.pool.mark().cloned()
    }

    fn root(&self, key: &(PathBuf, String)) -> Option<&Root> {
        self.groups.get(&key.0)?.roots.get(&key.1)
    }
}

/// `Pool::new`'s normalisation, so a joining config compares as the live one.
fn normal(mut config: Config) -> Config {
    config.host_slots = config.host_slots.max(1);
    if !is_background_share(config.background_share) {
        config.background_share = DEFAULT_BACKGROUND_SHARE;
    }
    config
}

/// Performs a mark update. Errors are counted and swallowed as TS swallows
/// them; the next refresh writes the mark again. `written` follows what the
/// file holds: the time of the last successful write, `None` once cleared.
fn apply(io: &mut Io, dir: &Path, id: &str, update: Update, written: &mut Option<i64>, now: i64) {
    let wrote = matches!(update, Update::Write(_));
    let done = match update {
        Update::Write(mark) => {
            io.mark_writes += 1;
            write_mark(dir, &marks::to_file(&mark))
        }
        Update::Clear => {
            io.mark_clears += 1;
            clear_mark(dir, &JsString::from(id))
        }
    };
    match done {
        Err(_) => io.failed_writes += 1,
        Ok(()) => *written = wrote.then_some(now),
    }
}

/// A sibling's in-memory mark counts only while its file would: written
/// less than `MARK_FRESH_MS` ago. A root that stopped looking and holds
/// nothing stops counting, as a peer process's stale file does.
fn fresh_sibling(root: &Root, now: i64) -> Option<squeal_scheduler::capacity::host::Mark> {
    let at = root.written?;
    squeal_scheduler::capacity::host::fresh(at, now)
        .then(|| root.pool.mark().cloned())
        .flatten()
}
