//! The execution host (rows 032-400 and 032-556): the clone's host
//! `Capacity` paired with its one sleeping agent thread (389),
//! the agent (378) with the clone's one CPU split (375, 388) built on that
//! thread, over the real process identity, wall clock and platform CPU
//! source. Owners, the thread, the agent and the split read one monotonic
//! origin. The service hands the `Capacity` to its owners, submits resolved
//! worktrees (372) and calls `tend` at each tick. See `runtime/NOTES.md`.

mod keeper;
mod platform;

use std::num::NonZeroUsize;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use squeal_presence::host::HostEnv;
use squeal_scheduler::capacity::host::Config;
use squeal_scheduler::capacity::{Admission, Capacity};

use super::agent::Agent;
use super::cpu::CloneSplit;
use super::thread::{Factory, Health, Host, Snapshot, Submitted};
use super::{HostPools, Worktree};

use keeper::{Keeper, Start};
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
    /// How long the clone stays on its own limits after the first death of
    /// the thread. Each further death doubles it ([`PAUSE`]).
    pub pause: Duration,
}

/// [`Options::pause`] in production.
pub const PAUSE: Duration = Duration::from_secs(60);

/// The clone's host-leased `Capacity` and the thread that answers it.
/// Dropping it stops the thread without joining it.
pub struct Runtime {
    capacity: Capacity,
    keeper: Mutex<Keeper>,
    origin: Instant,
}

/// The pool thread, for the daemon's own statistics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// `Failed` from a thread's death until the next one starts.
    pub health: Health,
    /// Threads started after the first one.
    pub restarts: u64,
}

impl Runtime {
    /// Builds the paired `Capacity` and starts its agent thread; the agent,
    /// its driver and its CPU split are made on that thread. `Err`: no
    /// thread could start, and the daemon cannot run its others either.
    pub fn start(options: Options) -> std::io::Result<Self> {
        let Options {
            limit,
            registrations,
            origin,
            platform,
            pause,
        } = options;
        let (capacity, exchange) = Capacity::with_host(limit, registrations);
        let Platform {
            uid,
            pid,
            wall,
            cpu,
        } = platform;
        let start: Start = Box::new(move |exchange, seen| {
            let (wake, wall, cpu) = (exchange.wake(), wall.clone(), cpu.clone());
            let factory: Factory = Box::new(move || {
                let opened = platform::open(&cpu, pid, origin);
                let _ = seen.set(match &opened {
                    None => Source::Absent,
                    Some(s) if s.has_host() => Source::TreeAndHost,
                    Some(_) => Source::Tree,
                });
                let split = CloneSplit::new(opened, Box::new(move || platform::millis(origin)));
                let pools = HostPools::new(uid, pid, Box::new(move || wall()));
                Agent::with_cpu(exchange, pools, Box::new(move || ms(origin)), split)
            });
            Host::spawn(factory, wake, Box::new(move || ms(origin)))
        });
        let keeper = Mutex::new(Keeper::new(start, pause, exchange)?);
        Ok(Self {
            capacity,
            keeper,
            origin,
        })
    }

    /// Nothing panics under this lock; a poisoned one is still consistent.
    fn keeper(&self) -> MutexGuard<'_, Keeper> {
        self.keeper.lock().unwrap_or_else(|p| p.into_inner())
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
    /// this returns, the thread registers it at its next wake, or the next
    /// thread does. Memory only: safe on a registration thread.
    pub fn register(&self, admission: &Admission, worktree: Worktree) -> Submitted {
        self.keeper().register(admission, worktree)
    }

    /// Looks after the thread (`runtime/keeper.rs`). The service calls it at
    /// every tick. Memory only, but for a thread's start.
    pub fn tend(&self) {
        self.keeper().tend(&self.capacity, Instant::now());
    }

    /// The CPU state the thread opened; `None` until its factory ran.
    pub fn source(&self) -> Option<Source> {
        self.keeper().source.get().copied()
    }

    /// Whether it takes registrations. A dead thread's clone does.
    pub fn serving(&self) -> bool {
        let keeper = self.keeper();
        !keeper.stopped && !matches!(keeper.health(), Health::Draining | Health::Ended)
    }

    pub fn health(&self) -> Health {
        self.keeper().health()
    }

    pub fn state(&self) -> State {
        self.keeper().state()
    }

    pub fn snapshot(&self) -> Snapshot {
        let keeper = self.keeper();
        (keeper.host.as_ref()).map_or_else(Snapshot::default, Host::snapshot)
    }

    /// Submissions the thread has not taken yet.
    pub fn queued(&self) -> usize {
        self.keeper().host.as_ref().map_or(0, Host::queued)
    }

    /// Asks the thread to end once nothing is held, and starts no other.
    /// Never waits.
    pub fn stop(&self) {
        let mut keeper = self.keeper();
        keeper.stopped = true;
        if let Some(host) = &keeper.host {
            host.stop();
        }
    }

    /// Stops and waits at most `within` (`Host::finish`). `Ok(Ended)`:
    /// nothing is held. `Ok(Failed)`: the agent is forgotten with its
    /// permits until the process exits. `Err(self)`: still draining (a
    /// root, demand or lease is held, `snapshot().tracked`); keep it.
    /// Only from a teardown thread.
    pub fn finish(self, within: Duration) -> Result<Health, Box<Self>> {
        self.stop();
        let host = self.keeper().host.take();
        match host.map(|h| h.finish(within)) {
            None => Ok(self.health()),
            Some(Ok(health)) => Ok(health),
            Some(Err(host)) => {
                self.keeper().host = Some(host);
                Err(Box::new(self))
            }
        }
    }
}

/// Whole ms since `origin`, as the registration pool's `now`.
fn ms(origin: Instant) -> u64 {
    u64::try_from(origin.elapsed().as_millis()).unwrap_or(u64::MAX)
}
