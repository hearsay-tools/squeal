//! The host facts `status` reads outside the store (row 032-16): the load (`hostLoad`), the pid
//! namespace, process liveness, and the slot permits, as TypeScript reads them on Linux and
//! macOS. [`HostProbes`] is the real [`squeal_states::Probes`].

mod load;
mod permits;
mod process;
mod slot;

use std::cell::OnceCell;

use squeal_states::{HarnessProcess, HeldPermit, Probes};

pub use load::host_load;
pub use permits::{SLOW_GROUP, held_permits, read_record};
pub use process::{ProcStat, harness_gone, pid_namespace, pid_runs, read_proc_stat};
pub use slot::{
    GroupSlotScope, HostEnv, RepositoryId, SlotDir, group_slot_scope, repository_id, slow_slot_dir,
    slow_slot_dir_of, user_config_path,
};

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

    /// The probes with the environment and uid given, for tests.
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
