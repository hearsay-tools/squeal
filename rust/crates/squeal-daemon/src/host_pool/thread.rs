//! One sleeping host agent thread per clone (row 032-389). The thread
//! builds the clone's `Agent` itself (it is not `Send`), registers the
//! roots submitted to it, runs `Agent::round` and sleeps in `Agent::wait`
//! until the round's deadline or a wake. No service, registration or
//! activation wiring here. See `thread/NOTES.md` for the lifecycle and who
//! owns which failure.

mod queue;
mod run;

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use squeal_scheduler::capacity::{Admission, Prepared, Root, Stats, Wake};

use super::agent::{Agent, Counts, Round, limits_of};
use super::{Io, Worktree};

use queue::Queue;

/// Builds the agent on its own thread.
pub type Factory = Box<dyn FnOnce() -> Agent + Send>;
/// The clone's monotonic ms, the same origin the agent and owners use.
pub type Mono = Box<dyn Fn() -> u64 + Send>;

/// Where the thread stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Health {
    /// The factory has not returned yet.
    Starting,
    Running,
    /// `stop` was called: rounds go on until no root, demand or lease is
    /// left, then the agent is dropped and the thread ends. A quarantined
    /// `Admission` (failed fence) keeps it here until the process exits.
    Draining,
    /// The factory, a registration, a round or the loop panicked. Terminal
    /// for this thread. The agent and every permit it holds are kept until
    /// [`Host::discard`]: work it already granted keeps its permits, new
    /// host demands stay pending. `Runtime::tend` takes over from here.
    Failed(String),
    /// Drained and the agent dropped: nothing is held.
    Ended,
}

/// A submission's outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submitted {
    /// Limits are set; the thread registers the worktree at its next wake,
    /// always before it ends.
    Queued,
    /// The root already had limits (a duplicate, queued or registered), is
    /// another pool's, or retired: nothing changed, the worktree dropped.
    Dropped,
    /// `stop` was called, or the thread failed or ended: nothing set, the
    /// worktree dropped.
    Closed,
}

/// Counters after the last round, for cadence checks and diagnostics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub rounds: u64,
    pub last: Option<Round>,
    pub counts: Counts,
    pub io: Io,
    pub stats: Stats,
    /// What the agent keeps (`Agent::tracked`): nonzero blocks the end.
    pub tracked: usize,
    /// Times the thread parked, and of those without any timer.
    pub parks: u64,
    pub untimed: u64,
}

struct Inner {
    queue: Queue,
    stop: bool,
    /// A failed thread drops its agent, permits included, before it exits.
    discard: bool,
    health: Health,
    snapshot: Snapshot,
    /// The thread's function returned.
    exited: bool,
}

/// State shared between the handle and the thread. Lock order: this mutex
/// before the pool mutex (a submission prepares limits under both); the
/// thread never takes this one while it holds the pool mutex. No user
/// value is dropped under it.
struct Shared {
    inner: Mutex<Inner>,
    /// Signalled on `stop` and when the thread exits.
    changed: Condvar,
}

impl Shared {
    /// Nothing panics under this lock; a poisoned one is still consistent.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// The handle the daemon keeps. Dropping it stops the thread without
/// joining it.
pub struct Host {
    shared: Arc<Shared>,
    wake: Wake,
    thread: Option<JoinHandle<()>>,
}

impl Host {
    /// Starts the thread. `wake` comes from the `Exchange` the factory
    /// moves in (`Exchange::wake`, taken before). `Err`: no thread. The
    /// caller must then refuse host-leased work for this clone (stop it);
    /// it must not keep a host `Capacity` nobody answers, nor fall back to
    /// clone-only admission: only an actual pool I/O failure runs ungranted.
    pub fn spawn(factory: Factory, wake: Wake, mono: Mono) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner {
                queue: Queue::default(),
                stop: false,
                discard: false,
                health: Health::Starting,
                snapshot: Snapshot::default(),
                exited: false,
            }),
            changed: Condvar::new(),
        });
        let s = shared.clone();
        let thread = std::thread::Builder::new()
            .name("squeal-host-agent".into())
            .spawn(move || run::thread(&s, factory, &mono))?;
        Ok(Self {
            shared,
            wake,
            thread: Some(thread),
        })
    }

    /// Submits `admission`'s worktree. Its limits are set before this
    /// returns, so its first planning turn sees them; the thread registers
    /// it with the driver at its next wake. Memory only, two brief locks:
    /// safe on a registration or owner thread.
    pub fn register(&self, admission: &Admission, worktree: Worktree) -> Submitted {
        let (root, limits) = (admission.root(), limits_of(&worktree.config));
        let mut inner = self.shared.lock();
        if inner.stop || matches!(inner.health, Health::Failed(_) | Health::Ended) {
            drop(inner);
            return Submitted::Closed;
        }
        if self.wake.prepare(admission, limits) != Prepared::Fresh {
            drop(inner);
            return Submitted::Dropped;
        }
        let pruned = inner.queue.prune(|r| self.wake.live(r));
        inner.queue.push(root, worktree);
        drop(inner);
        drop(pruned);
        self.wake.kick();
        Submitted::Queued
    }

    /// Queues `root`'s worktree again for a new agent: its limits are set.
    pub(super) fn again(&self, root: Root, worktree: Worktree) {
        self.shared.lock().queue.push(root, worktree);
        self.wake.kick();
    }

    /// Lets a failed thread drop its agent and exit. Only once no running
    /// tier holds its permits (`Capacity::host_held`). Never waits: `true`
    /// once the thread has returned, and the handle can go.
    pub(super) fn discard(&self) -> bool {
        let mut inner = self.shared.lock();
        (inner.stop, inner.discard) = (true, true);
        let exited = inner.exited;
        drop(inner);
        self.shared.changed.notify_all();
        exited
    }

    /// Asks the thread to end once nothing is held. Never waits. Later
    /// submissions are `Closed`; queued ones are still registered.
    pub fn stop(&self) {
        let mut inner = self.shared.lock();
        inner.stop = true;
        if inner.health == Health::Running {
            inner.health = Health::Draining;
        }
        drop(inner);
        self.shared.changed.notify_all();
        self.wake.kick();
    }

    pub fn health(&self) -> Health {
        self.shared.lock().health.clone()
    }

    pub fn snapshot(&self) -> Snapshot {
        self.shared.lock().snapshot
    }

    /// Submissions not yet taken by the thread.
    pub fn queued(&self) -> usize {
        self.shared.lock().queue.len()
    }

    /// Stops the thread and waits at most `within` for it to exit. `Ok`
    /// with `Ended`, or `Failed` (its agent forgotten: permits held until
    /// the process exits). `Err(self)`: still draining (a root, demand or
    /// lease is held, `snapshot().tracked`), not safe to join; keep the
    /// handle. Only from a teardown thread, never an owner or planner.
    pub fn finish(mut self, within: Duration) -> Result<Health, Self> {
        self.stop();
        let until = Instant::now() + within;
        let mut inner = self.shared.lock();
        while !inner.exited {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                drop(inner);
                return Err(self);
            }
            inner = (self.shared.changed.wait_timeout(inner, left))
                .map_or_else(|p| p.into_inner().0, |(g, _)| g);
        }
        let health = inner.health.clone();
        drop(inner);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        Ok(health)
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.stop();
        }
    }
}
