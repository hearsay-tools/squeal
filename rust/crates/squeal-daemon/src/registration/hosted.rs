//! Hosted registration (row 032-410): an opt-in pool whose owners share the
//! execution host's `Capacity` and clock origin (400 `Runtime`). Each root
//! resolves its own host settings once on its owner thread and submits them
//! to the runtime exactly once, before its journal, engine, lint or remote
//! return can plan. See `NOTES.md`, "Hosted registration".
use super::{Owner, Owners};
use crate::{
    host_pool::{
        runtime::Runtime,
        settings::{HostSettings, host_env},
        thread::Submitted,
    },
    scratch::Scratch,
    socket::Settings,
    writer::Writer,
};
use squeal_presence::host::HostEnv;
use squeal_scheduler::capacity::Admission;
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

/// Resolves one root's host `HostSettings`. Runs once per registration on that
/// root's owner thread, never under the pool's root lock or on the agent.
/// `Err` refuses the registration (032-403 decides which inputs refuse).
pub type Resolve = Box<dyn Fn(&Root<'_>) -> io::Result<HostSettings> + Send + Sync>;

impl Owners {
    /// Owners on the host's `Capacity` and clock origin (the service since
    /// 032-556). Each registration resolves its settings with `resolve` and
    /// submits them before it plans. `Owners::new` is clone-only, for tests.
    pub fn hosted(
        scratch: Scratch,
        main: Writer,
        host: Host,
        temp_parent: PathBuf,
        quiet_after: Duration,
    ) -> io::Result<Self> {
        let runtime = &host.runtime;
        let (capacity, origin) = (runtime.capacity().clone(), runtime.origin());
        let host = Some(host);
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

/// What the clone shares with its registrations.
pub struct Host {
    pub runtime: Arc<Runtime>,
    pub resolve: Resolve,
    /// The runtime directory of a registration that names none. Only a
    /// development scratch has one: its tests must not take, or wait for,
    /// this computer's own test slots.
    pub private: Option<PathBuf>,
}

/// The outcome of the hosted step, before anything else starts.
pub(super) enum Admit {
    /// Limits are set and the worktree is queued for the agent.
    Queued(Box<super::slots::Slots>),
    /// The handle was stopped while resolving: nothing was submitted.
    Stopped,
}

impl Host {
    /// A cheap synchronous refusal before taking an admission. Not proof
    /// of admission: the owner thread's submission is the authority.
    pub(super) fn open(&self, settings: &Settings) -> io::Result<()> {
        if !self.runtime.serving() {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "the execution host is not serving",
            ));
        }
        if cfg!(feature = "dev-harness") {
            own_pool(&self.named(settings))?;
        }
        Ok(())
    }

    /// The environment whose directory holds the pool.
    fn env(&self, settings: &Settings) -> HostEnv {
        existing(self.named(settings))
    }

    fn named(&self, settings: &Settings) -> HostEnv {
        let mut env = host_env(&settings.env, &settings.home);
        let private = || Some(self.private.as_ref()?.to_str()?.to_owned());
        env.xdg_runtime_dir = env.xdg_runtime_dir.or_else(private);
        env
    }

    /// Resolves this root's settings and submits them once. `Err`: the
    /// resolver failed, or the runtime refused (`Dropped`, `Closed`).
    pub(super) fn admit(
        &self,
        owner: &Owner,
        settings: &Settings,
        admission: &Admission,
    ) -> io::Result<Admit> {
        let env = self.env(settings);
        let resolved = (self.resolve)(&Root {
            worktree_id: &owner.id,
            root: &settings.root,
            common_dir: owner.pool.scratch.common_dir(),
            env: &env,
        })?;
        let config = resolved.config;
        if config.id != owner.id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("host settings for {} name {}", owner.id, config.id),
            ));
        }
        if owner.mail.stopped() {
            return Ok(Admit::Stopped);
        }
        let slots = super::slots::Slots::new(owner, &env, resolved.user_group_slots);
        match self
            .runtime
            .register(admission, Runtime::worktree(env, config))
        {
            Submitted::Queued => Ok(Admit::Queued(Box::new(slots))),
            refused => Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                format!("the execution host refused {}: {refused:?}", owner.id),
            )),
        }
    }
}

/// The pool makes its directory with the parents. A runtime directory that
/// does not exist must stay so: this daemon's socket is in the fallback
/// because of that, and later commands would look for it in the new one. The
/// pool then is in the fallback too, `/tmp/squeal-<uid>`.
fn existing(mut env: HostEnv) -> HostEnv {
    let dir = env.xdg_runtime_dir.as_deref().map(Path::new);
    if dir.is_some_and(|d| d.is_absolute() && matches!(d.try_exists(), Ok(false))) {
        env.xdg_runtime_dir = None;
    }
    env
}

/// A build for tests refuses this computer's real pool: a test that forgot
/// its own `XDG_RUNTIME_DIR` would take slots from the user's daemons, and
/// pass or fail with their load.
fn own_pool(env: &HostEnv) -> io::Result<()> {
    use squeal_presence::host::{slow_slot_dir, uid};
    let real = |p: PathBuf| p.canonicalize().unwrap_or(p);
    let uid = uid();
    let dir = real(slow_slot_dir(env, uid));
    let run = PathBuf::from(format!("/run/user/{uid}/squeal"));
    if dir != real(slow_slot_dir(&HostEnv::default(), uid)) && dir != real(run) {
        return Ok(());
    }
    let why = format!(
        "a test registration must name its own XDG_RUNTIME_DIR, not {}",
        dir.display()
    );
    eprintln!("{why}");
    Err(io::Error::new(io::ErrorKind::PermissionDenied, why))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_runtime_directory_gives_the_pool_the_fallback() {
        let tmp = tempfile::tempdir().unwrap();
        let of = |dir: &Path| {
            let xdg_runtime_dir = Some(dir.to_str().unwrap().to_owned());
            existing(HostEnv {
                xdg_runtime_dir,
                ..HostEnv::default()
            })
            .xdg_runtime_dir
        };
        assert_eq!(of(tmp.path()).as_deref(), tmp.path().to_str());
        assert_eq!(of(&tmp.path().join("run")), None);
        assert!(!tmp.path().join("run").exists());
    }
}
