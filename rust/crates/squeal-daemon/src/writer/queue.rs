use super::{Completion, Priority, Rejected, stored::Board, transaction::Worker};
use crate::bell::Bell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, Weak, atomic::AtomicU64};
use std::time::{Duration, Instant};

pub const CAPACITY: usize = 64;
const IDLE: Duration = Duration::from_secs(1);
/// While a hook's read is kept. A shrink drops it, and then the next hook reads
/// and decodes every check of its worktree again: 0.5 to 0.7 s of its 1.8 s for
/// 46,000 checks. The tool calls of a working agent are seconds apart (032-549).
const WARM: Duration = Duration::from_secs(30);

/// Per database, cumulative except `depth`, `active`, `closed` and `idle`.
#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub committed_changes: u64,
    pub max_hold: Duration,
    pub holds_over_250ms: u64,
    /// BEGIN IMMEDIATE only, including no-op commits and rollbacks.
    pub write_max_hold: Duration,
    pub write_holds_over_250ms: u64,
    pub recent_holds: VecDeque<Hold>,
    pub submitted: u64,
    pub commits: u64,
    pub failures: u64,
    pub ambiguous: u64,
    pub fences: u64,
    pub full: u64,
    pub wait: Duration,
    pub busy: Duration,
    pub busy_attempts: u64,
    pub shrinks: u64,
    pub checkpoint_busy: u64,
    pub maintenance_errors: u64,
    pub depth: usize,
    pub peak_depth: usize,
    pub active: bool,
    /// When the active entry was taken.
    pub since: Option<Instant>,
    pub idle: bool,
    pub closed: bool,
}

#[derive(Debug, Clone)]
pub struct Hold {
    pub kind: &'static str,
    pub root: Arc<str>,
    pub mode: &'static str,
    pub duration: Duration,
    pub changes: u64,
    pub rollback: bool,
}

pub(super) struct Entry {
    pub root: Arc<str>,
    pub priority: Priority,
    pub queued: Instant,
    pub run: Box<dyn FnOnce(&mut Worker) + Send>,
}

#[derive(Default)]
struct State {
    entries: VecDeque<Entry>,
    stats: Stats,
}

impl State {
    fn take(&mut self) -> Option<Entry> {
        let mut seen = HashSet::new();
        let (index, _) = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, job)| seen.insert(&job.root))
            .min_by_key(|(_, job)| job.priority)?;
        let entry = self.entries.remove(index)?;
        self.stats.wait += entry.queued.elapsed();
        self.stats.depth = self.entries.len();
        self.stats.active = true;
        self.stats.since = Some(Instant::now());
        Some(entry)
    }
}

#[derive(Default)]
pub(super) struct Queue {
    state: Mutex<State>,
    wake: Condvar,
    beats: Arc<AtomicU64>,
    /// Of the worktrees that look at this store after each job (032-591).
    bells: Mutex<Vec<Weak<Bell>>>,
    stored: Board,
    /// The commits that changed a row, by the worktree they were made for.
    changed: Mutex<HashMap<Arc<str>, u64>>,
}

impl Queue {
    pub fn enqueue<T, R>(
        &self,
        payload: T,
        build: impl FnOnce(T) -> (Entry, R),
    ) -> Result<R, Rejected<T>> {
        let mut state = self.state.lock().unwrap();
        if state.stats.closed {
            return Err(Rejected::Closed(payload));
        }
        if state.entries.len() >= CAPACITY {
            state.stats.full += 1;
            return Err(Rejected::Full(payload));
        }
        let (entry, reply) = build(payload);
        state.entries.push_back(entry);
        state.stats.depth = state.entries.len();
        state.stats.peak_depth = state.stats.peak_depth.max(state.stats.depth);
        state.stats.idle = false;
        state.stats.submitted += 1;
        self.wake.notify_one();
        Ok(reply)
    }

    pub fn close(&self) {
        self.state.lock().unwrap().stats.closed = true;
        self.wake.notify_one();
    }

    pub fn beats(&self) -> Arc<AtomicU64> {
        self.beats.clone()
    }

    pub fn stored(&self) -> &Board {
        &self.stored
    }

    pub fn attach(&self, bell: &Arc<Bell>) {
        self.bells.lock().unwrap().push(Arc::downgrade(bell));
    }

    fn ring(&self) {
        self.bells.lock().unwrap().retain(|bell| {
            let bell = bell.upgrade();
            bell.inspect(|b| b.ring()).is_some()
        });
    }

    pub fn stats(&self) -> Stats {
        self.state.lock().unwrap().stats.clone()
    }

    /// How many commits for this worktree have changed a row.
    pub fn changed(&self, root: &str) -> u64 {
        let changed = self.changed.lock().unwrap();
        changed.get(root).copied().unwrap_or(0)
    }

    pub fn record<T>(&self, job: &super::Job<T>, duration: Duration, changes: u64, rollback: bool) {
        if changes > 0 {
            let mut changed = self.changed.lock().unwrap();
            *changed.entry(job.root.clone()).or_default() += 1;
        }
        let stats = &mut self.state.lock().unwrap().stats;
        stats.committed_changes += changes;
        stats.max_hold = stats.max_hold.max(duration);
        let write = matches!(job.behavior, rusqlite::TransactionBehavior::Immediate);
        if write {
            stats.write_max_hold = stats.write_max_hold.max(duration);
        }
        if duration > Duration::from_millis(250) {
            stats.write_holds_over_250ms += u64::from(write);
            stats.holds_over_250ms += 1;
            if stats.recent_holds.len() == 16 {
                stats.recent_holds.pop_front();
            }
            stats.recent_holds.push_back(Hold {
                kind: job.kind(),
                root: job.root.clone(),
                duration,
                changes,
                rollback,
                mode: match job.behavior {
                    rusqlite::TransactionBehavior::Deferred => "deferred",
                    _ => "immediate",
                },
            });
        }
    }

    pub fn busy(&self, elapsed: Duration) {
        let stats = &mut self.state.lock().unwrap().stats;
        stats.busy_attempts += 1;
        stats.busy += elapsed;
    }

    pub fn fenced(&self) {
        let stats = &mut self.state.lock().unwrap().stats;
        stats.active = false;
        stats.fences += 1;
    }

    pub fn cancelled(&self) {
        self.state.lock().unwrap().stats.active = false;
    }

    pub fn finished<T>(&self, reply: &Completion<T>) {
        let stats = &mut self.state.lock().unwrap().stats;
        stats.active = false;
        match reply {
            Completion::Committed(_) => stats.commits += 1,
            Completion::RolledBack { .. } => stats.failures += 1,
            Completion::Ambiguous(_) => {
                stats.ambiguous += 1;
                stats.failures += 1;
            }
        }
    }

    pub fn run(&self, mut worker: Worker) -> io::Result<()> {
        let mut state = self.state.lock().unwrap();
        worker.watch();
        let mut quiet = Instant::now();
        loop {
            if let Some(entry) = state.take() {
                drop(state);
                // No SQLite, job code, payload drop or reply under the queue lock.
                if catch_unwind(AssertUnwindSafe(|| (entry.run)(&mut worker))).is_err() {
                    worker.db.take();
                    if self.stats().active {
                        self.finished(&Completion::<()>::Ambiguous(io::Error::other(
                            "writer unwound",
                        )));
                    }
                }
                // After `active` ended, so that a worktree can keep what it reads.
                self.ring();
                quiet = Instant::now();
                state = self.state.lock().unwrap();
            } else if state.stats.closed {
                drop(state);
                return worker.close();
            } else if state.stats.idle {
                state = self.wake.wait(state).unwrap();
            } else {
                // A read can become warm during the first wait.
                let idle = if worker.warm() { WARM } else { IDLE };
                let left = idle.saturating_sub(quiet.elapsed());
                let (guard, _) = self
                    .wake
                    .wait_timeout_while(state, left, |s| s.entries.is_empty() && !s.stats.closed)
                    .unwrap();
                state = guard;
                let idle = if worker.warm() { WARM } else { IDLE };
                if quiet.elapsed() >= idle && state.entries.is_empty() && !state.stats.closed {
                    drop(state);
                    let result = worker.shrink();
                    state = self.state.lock().unwrap();
                    match result {
                        Ok(Some(busy)) => {
                            state.stats.shrinks += 1;
                            state.stats.checkpoint_busy += u64::from(busy);
                        }
                        Ok(None) => (),
                        Err(_) => state.stats.maintenance_errors += 1,
                    }
                    state.stats.idle = state.entries.is_empty();
                }
            }
        }
    }
}
