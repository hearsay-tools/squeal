//! Hosted registration (row 032-410): an opt-in pool whose owners share the
//! execution host's `Capacity` and clock origin (400 `Runtime`). Each root
//! resolves its own host settings once on its owner thread and submits them
//! to the runtime exactly once, before its journal, engine, lint or remote
//! return can plan. See `NOTES.md`, "Hosted registration".
use super::{Owner, Owners};
use crate::{
    host_pool::{
        runtime::Runtime,
        settings::host_env,
        thread::{Health, Submitted},
    },
    scratch::Scratch,
    socket::Settings,
    writer::Writer,
};
use squeal_presence::host::HostEnv;
use squeal_scheduler::capacity::{Admission, host::Config};
use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// What one registration gives its resolver: its own id, root, the clone's
/// common dir and the registration's environment, never the daemon's.
pub struct Root<'a> {
    /// The stored worktree id (`layout::worktree_id_of_real_path`).
    pub worktree_id: &'a str,
    pub root: &'a Path,
    pub common_dir: &'a Path,
    /// `settings::host_env(&settings.env, &settings.home)`.
    pub env: &'a HostEnv,
}

/// Resolves one root's host `Config`. Runs once per registration on that
/// root's owner thread, never under the pool's root lock or on the agent.
/// `Err` refuses the registration (032-403 decides which inputs refuse).
pub type Resolve = Box<dyn Fn(&Root<'_>) -> io::Result<Config> + Send + Sync>;

impl Owners {
    /// Opt-in (032-410): owners on `runtime`'s host-leased `Capacity` and
    /// clock origin. Each registration resolves its settings with `resolve`
    /// and submits them before it plans. `Owners::new` is unchanged.
    pub fn hosted(
        scratch: Scratch,
        main: Writer,
        runtime: Arc<Runtime>,
        temp_parent: PathBuf,
        quiet_after: Duration,
        resolve: Resolve,
    ) -> io::Result<Self> {
        let (capacity, origin) = (runtime.capacity().clone(), runtime.origin());
        let host = Some(Host { runtime, resolve });
        Self::build(
            scratch,
            main,
            capacity,
            temp_parent,
            quiet_after,
            origin,
            host,
        )
    }
}

pub(super) struct Host {
    runtime: Arc<Runtime>,
    resolve: Resolve,
}

/// The outcome of the hosted step, before anything else starts.
pub(super) enum Admit {
    /// Limits are set and the worktree is queued for the agent.
    Queued,
    /// The handle was stopped while resolving: nothing was submitted.
    Stopped,
}

impl Host {
    /// A cheap synchronous refusal before taking an admission. Not proof
    /// of admission: the owner thread's submission is the authority.
    pub fn open(&self) -> io::Result<()> {
        match self.runtime.health() {
            Health::Starting | Health::Running => Ok(()),
            _ => Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "the execution host is not serving",
            )),
        }
    }

    /// Resolves this root's settings and submits them once. `Err`: the
    /// resolver failed, or the runtime refused (`Dropped`, `Closed`).
    pub(super) fn admit(
        &self,
        owner: &Owner,
        settings: &Settings,
        admission: &Admission,
    ) -> io::Result<Admit> {
        let env = host_env(&settings.env, &settings.home);
        let config = (self.resolve)(&Root {
            worktree_id: &owner.id,
            root: &settings.root,
            common_dir: owner.pool.scratch.common_dir(),
            env: &env,
        })?;
        if config.id != owner.id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("host settings for {} name {}", owner.id, config.id),
            ));
        }
        if owner.mail.stopped() {
            return Ok(Admit::Stopped);
        }
        match self
            .runtime
            .register(admission, Runtime::worktree(env, config))
        {
            Submitted::Queued => Ok(Admit::Queued),
            refused => Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                format!("the execution host refused {}: {refused:?}", owner.id),
            )),
        }
    }
}
