//! The execution host, constructed but not yet enabled (row 032-400): the
//! clone's host `Capacity` paired with its one sleeping agent thread (389),
//! the agent (378) with the clone's one CPU split (375, 388) built on that
//! thread, over the real process identity, wall clock and platform CPU
//! source. Owners, the thread, the agent and the split read one monotonic
//! origin. Nothing here starts, registers or activates anything by itself:
//! the integrating caller hands the `Capacity` to its owners and submits
//! resolved worktrees (372). See `runtime/NOTES.md`.

mod platform;

use std::num::NonZeroUsize;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use squeal_presence::host::HostEnv;
use squeal_scheduler::capacity::host::Config;
use squeal_scheduler::capacity::{Admission, Capacity};

use super::agent::Agent;
use super::cpu::CloneSplit;
use super::thread::{Factory, Health, Host, Snapshot, Submitted};
use super::{HostPools, Worktree};

pub use platform::{CpuSource, Platform, Source, wall_ms};

/// What the clone's execution host is built from.
pub struct Options {
    /// The clone's worker slots (`Capacity::with_host`'s limit).
    pub limit: NonZeroUsize,
    /// The most live registrations the clone serves.
    pub registrations: NonZeroUsize,
    /// The clone's monotonic origin. Owners pass [`Runtime::now`] (ms since
    /// it) to `Admission::turn`; the thread, the agent and the CPU split
    /// read the same.
    pub origin: Instant,
    pub platform: Platform,
}

/// The clone's host-leased `Capacity` and the thread that answers it.
/// Dropping it stops the thread without joining it.
pub struct Runtime {
    capacity: Capacity,
    host: Host,
    origin: Instant,
    source: Arc<OnceLock<Source>>,
}

impl Runtime {
    /// Builds the paired `Capacity` and starts its agent thread; the agent,
    /// its driver and its CPU split are made on that thread. `Err`: no
    /// thread could start. The paired `Capacity` is dropped with the
    /// error: the caller has no host `Capacity` nobody answers, and gets no
    /// clone-only one in its place. It refuses host-leased work instead.
    pub fn start(options: Options) -> std::io::Result<Self> {
        let Options {
            limit,
            registrations,
            origin,
            platform,
        } = options;
        let (capacity, exchange) = Capacity::with_host(limit, registrations);
        let wake = exchange.wake();
        let source = Arc::new(OnceLock::new());
        let seen = source.clone();
        let Platform {
            uid,
            pid,
            wall,
            cpu,
        } = platform;
        let factory: Factory = Box::new(move || {
            let opened = platform::open(&cpu, pid, origin);
            let _ = seen.set(match &opened {
                None => Source::Absent,
                Some(s) if s.has_host() => Source::TreeAndHost,
                Some(_) => Source::Tree,
            });
            let split = CloneSplit::new(opened, Box::new(move || platform::millis(origin)));
            let pools = HostPools::new(uid, pid, wall);
            Agent::with_cpu(exchange, pools, Box::new(move || ms(origin)), split)
        });
        let host = Host::spawn(factory, wake, Box::new(move || ms(origin)))?;
        Ok(Self {
            capacity,
            host,
            origin,
            source,
        })
    }

    /// The host-leased pool, for the clone's owners (`Capacity::register`).
    pub fn capacity(&self) -> &Capacity {
        &self.capacity
    }

    pub fn origin(&self) -> Instant {
        self.origin
    }

    /// The clone's monotonic ms, the `now` owners pass.
    pub fn now(&self) -> u64 {
        ms(self.origin)
    }

    /// A resolved worktree (032-372's `config`, the registration's own
    /// environment). The agent gives it the clone's CPU readers.
    pub fn worktree(env: HostEnv, config: Config) -> Worktree {
        Worktree {
            env,
            config,
            tree: None,
            host: None,
        }
    }

    /// Submits `admission`'s resolved worktree: its limits are set before
    /// this returns, the thread registers it at its next wake
    /// (`Host::register`). Memory only: safe on a registration thread.
    pub fn register(&self, admission: &Admission, worktree: Worktree) -> Submitted {
        self.host.register(admission, worktree)
    }

    /// The CPU state the thread opened; `None` until its factory ran.
    pub fn source(&self) -> Option<Source> {
        self.source.get().copied()
    }

    pub fn health(&self) -> Health {
        self.host.health()
    }

    pub fn snapshot(&self) -> Snapshot {
        self.host.snapshot()
    }

    /// Submissions the thread has not taken yet.
    pub fn queued(&self) -> usize {
        self.host.queued()
    }

    /// Asks the thread to end once nothing is held. Never waits.
    pub fn stop(&self) {
        self.host.stop();
    }

    /// Stops and waits at most `within` (`Host::finish`). `Ok(Ended)`:
    /// nothing is held. `Ok(Failed)`: the agent is forgotten with its
    /// permits until the process exits. `Err(self)`: still draining (a
    /// root, demand or lease is held, `snapshot().tracked`); keep it.
    /// Only from a teardown thread.
    pub fn finish(self, within: Duration) -> Result<Health, Self> {
        let Self {
            capacity,
            host,
            origin,
            source,
        } = self;
        host.finish(within).map_err(|host| Self {
            capacity,
            host,
            origin,
            source,
        })
    }
}

/// Whole ms since `origin`, as the registration pool's `now`.
fn ms(origin: Instant) -> u64 {
    u64::try_from(origin.elapsed().as_millis()).unwrap_or(u64::MAX)
}
