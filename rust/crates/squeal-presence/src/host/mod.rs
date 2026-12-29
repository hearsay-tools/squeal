//! The host facts `status` reads outside the store (row 032-16): the load (`hostLoad`), the pid
//! namespace, process liveness, and the slot permits, as TypeScript reads them on Linux and
//! macOS. [`HostProbes`] is the real [`Probes`].

mod load;
mod permits;
#[cfg(unix)]
pub mod pool;
mod process;
mod root;
mod slot;

use std::cell::OnceCell;

use squeal_json::Value;

pub use crate::sys::{home_dir, uid};
pub use load::host_load;
pub use permits::{SLOW_GROUP, held_permits, permit_names, read_record};
pub use process::{ProcStat, harness_gone, pid_namespace, pid_runs, program, read_proc_stat};
pub use root::ProcRoot;
pub use slot::{
    GroupSlotScope, HostEnv, RepositoryId, SlotDir, group_slot_scope, repository_id,
    runtime_slot_dir, slow_slot_dir, slow_slot_dir_of, user_config_path, xdg_path,
};

/// The host's load (`LoadNow`, `HostLoad`): the one-minute average, `None` where the platform has
/// none, and the CPUs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostLoad {
    pub one_minute: Option<f64>,
    pub cpus: i64,
}

/// A recorded harness process (`HarnessProcess`), as a command hold names it.
#[derive(Debug, Clone, PartialEq)]
pub struct HarnessProcess {
    pub pid: i64,
    /// The rest of the record, as stored.
    pub record: Value,
}

/// A permit of a slot that is held, as `heldPermits` reads it (`HeldPermit`).
#[derive(Debug, Clone, PartialEq)]
pub struct HeldPermit {
    /// `{ kind: "holder", pid, worktreeId, since, ... }`, `{ kind: "missing" }` or
    /// `{ kind: "unreadable" }`.
    pub record: Value,
    /// The permit's lock could not be tried (`unknown: true`).
    pub unknown: bool,
}

/// What the states sections read outside the store: process liveness and slot permits.
pub trait Probes {
    /// `harnessGone(process, pidNamespace())`: the process is surely gone.
    fn harness_gone(&self, process: &HarnessProcess) -> bool;
    /// `pidRuns(pid)`: `kill(pid, 0)` succeeds or is refused.
    fn pid_runs(&self, pid: i64) -> bool;
    /// `heldPermits({ dir, permits, group })`; `None` when it throws.
    fn held_permits(&self, dir: &str, permits: f64, group: &str) -> Option<Vec<HeldPermit>>;
    /// The slow group's permits as `slowSlotOf` reads them (its directory from the user's
    /// `capacity.groupSlotScope` and `XDG_RUNTIME_DIR`); `None` when reading them throws.
    fn slow_slot_permits(&self, permits: f64) -> Option<Vec<HeldPermit>>;
}

/// The machine as the states sections probe it, for one status read of one worktree.
#[derive(Debug)]
pub struct HostProbes {
    /// The worktree row's `commonDir`; `None` when it has no row.
    common_dir: Option<String>,
    env: HostEnv,
    uid: u32,
    /// `pidNamespace()`, read at its first use.
    namespace: OnceCell<Option<String>>,
}

impl HostProbes {
    /// The probes of the worktree whose row records `common_dir` (`None` without a row), in this
    /// process's environment and as its real uid.
    pub fn new(common_dir: Option<&str>) -> Self {
        Self::with_env(common_dir, HostEnv::of_process(), crate::sys::uid())
    }

    /// The probes with the worktree caller's environment and uid.
    pub fn with_env(common_dir: Option<&str>, env: HostEnv, uid: u32) -> Self {
        Self {
            common_dir: common_dir.map(str::to_owned),
            env,
            uid,
            namespace: OnceCell::new(),
        }
    }
}

impl Probes for HostProbes {
    fn harness_gone(&self, process: &HarnessProcess) -> bool {
        let namespace = self.namespace.get_or_init(pid_namespace);
        harness_gone(process, namespace.as_deref())
    }

    fn pid_runs(&self, pid: i64) -> bool {
        pid_runs(pid)
    }

    fn held_permits(&self, dir: &str, permits: f64, group: &str) -> Option<Vec<HeldPermit>> {
        held_permits(dir, permits, group, self.uid)
    }

    fn slow_slot_permits(&self, permits: f64) -> Option<Vec<HeldPermit>> {
        match slow_slot_dir_of(&self.env, self.uid, self.common_dir.as_deref())? {
            SlotDir::NoRepositoryId => Some(Vec::new()),
            SlotDir::At(dir) => held_permits(&dir.to_string_lossy(), permits, SLOW_GROUP, self.uid),
        }
    }
}
