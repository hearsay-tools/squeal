//! Takes what a removed worktree left in the clone's stores (032-666). One
//! thread, only while nobody needs the daemon: each step is one short write of
//! the lowest class, and a pause as long as the step follows it.
//!
//! A clone's hour (`prune:last-at`) is shared with the stable's daemons, so
//! that two processes never clean at the same time.
use super::{Desk, Service, hooks, registry::Way};
use crate::writer::{Completion, Effect, Job, Priority, Rejected};
use removal::{Removal, Worktree, registered};
use rusqlite::OptionalExtension;
use squeal_engine::assembly::compile_cache;
use squeal_store::StoreKind::{Code, Lint, Main};
use std::{
    collections::BTreeSet,
    io,
    path::PathBuf,
    sync::{Arc, atomic::Ordering::Relaxed},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
mod aging;
mod daily;
pub(crate) mod removal;

const FIRST: Duration = Duration::from_mins(1);
/// Between two looks at the folders. A removal needs two that agree.
const LOOK: Duration = Duration::from_mins(5);
const HOUR: Duration = Duration::from_hours(1);
/// After an hour without a free moment: between two steps, beside the runs.
const BESIDE: Duration = Duration::from_secs(1);
const TICK: Duration = Duration::from_millis(25);
const ANSWER: Duration = Duration::from_mins(1);

pub(super) fn spawn(desk: &Arc<Desk>) -> io::Result<JoinHandle<()>> {
    let desk = desk.clone();
    thread::Builder::new()
        .name("cleaner".into())
        .spawn(move || {
            if let Some(service) = desk.0.get() {
                let mut cleaner = Cleaner::new(service);
                let start = Instant::now();
                if service.scratch.is_live()
                    && cleaner.rest(Duration::from_secs(2)).is_ok()
                    && let Err(e) = cleaner.daily()
                    && e.kind() != io::ErrorKind::Interrupted
                {
                    eprintln!("store integrity check: {e}");
                }
                cleaner.run(FIRST.saturating_sub(start.elapsed()), LOOK);
            }
        })
}

struct Cleaner<'a> {
    service: &'a Service,
    /// Without their `.git` at the last look.
    gone: BTreeSet<Worktree>,
    /// The hour this cleaner took last.
    taken: Option<i64>,
    /// When it last began to look for what is too old.
    aged: Option<Instant>,
    /// Of the test hosts: the folder, the most it may take and the last look.
    host_cache: (Option<PathBuf>, u64, Option<Instant>),
    grew: fn() -> bool,
    /// Since when no moment was free.
    since: Instant,
    way: Arc<Way>,
    /// Keys of the next read. Less after one that gave way.
    page: usize,
}

/// The daemon stops, or the hour is another's.
struct Stopped;

impl From<Stopped> for io::Error {
    fn from(_: Stopped) -> Self {
        io::ErrorKind::Interrupted.into()
    }
}

impl<'a> Cleaner<'a> {
    fn new(service: &'a Service) -> Self {
        Self {
            service,
            gone: BTreeSet::new(),
            taken: None,
            aged: None,
            host_cache: (
                compile_cache::folder(&std::env::vars_os().collect()),
                compile_cache::MOST,
                None,
            ),
            grew: compile_cache::grew,
            since: Instant::now(),
            way: service.registry.lock().unwrap().way.clone(),
            page: aging::PAGE,
        }
    }

    fn run(&mut self, first: Duration, every: Duration) {
        let mut pause = first;
        while self.rest(pause).is_ok() {
            pause = every;
            if let Err(e) = self.round()
                && e.kind() != io::ErrorKind::Interrupted
            {
                eprintln!("cleaner: {e}");
            }
        }
    }

    fn round(&mut self) -> io::Result<()> {
        let removed = self.look()?;
        self.since = Instant::now();
        for worktree in removed {
            if !self.remove(worktree)? {
                return Ok(());
            }
        }
        self.trim_host_cache()?;
        if self.aged.is_none_or(|at| at.elapsed() >= HOUR) && self.claim()? {
            self.since = Instant::now();
            self.aged = Some(self.since);
            self.age()?;
        }
        Ok(())
    }

    /// Node only ever adds to it (032-1311). It is shared by all clones, and a
    /// file that another daemon took away meanwhile is no fault. Without a new
    /// host since the last look there is nothing to look at.
    fn trim_host_cache(&mut self) -> Result<(), Stopped> {
        let (Some(dir), most, last) = &self.host_cache else {
            return Ok(());
        };
        if last.is_some_and(|at| at.elapsed() < HOUR) || !(self.grew)() {
            return Ok(());
        }
        let (dir, most) = (dir.clone(), *most);
        self.moment()?;
        self.host_cache.2 = Some(Instant::now());
        if let Err(e) = compile_cache::trim(&dir, most, || self.halted()) {
            eprintln!("cache of the test hosts: {e}");
        }
        Ok(())
    }

    /// The worktrees that were gone at the look before too. A disk can come
    /// back, and a folder can be moved away and back.
    fn look(&mut self) -> io::Result<Vec<Worktree>> {
        let mut now = registered(&self.service.scratch)?;
        now.retain(|w| !self.halted() && w.gone(self.service.scratch.common_dir()));
        self.going()?;
        let now: BTreeSet<_> = now.into_iter().collect();
        let twice = now.intersection(&self.gone).cloned().collect();
        self.gone = now;
        Ok(twice)
    }

    /// Whether the hour is still this cleaner's.
    fn remove(&mut self, worktree: Worktree) -> io::Result<bool> {
        if self.held(&worktree) {
            return Ok(true);
        }
        if !self.claim()? {
            return Ok(false);
        }
        let mut removal = Removal::new(worktree);
        while self.moment().is_ok() && !self.held(&removal.worktree) {
            let start = Instant::now();
            if !self.step(&mut removal)? {
                break;
            }
            if self.pause(start).is_err() {
                break;
            }
        }
        Ok(true)
    }

    /// One write. False: nothing is left, or the worktree is back.
    fn step(&self, removal: &mut Removal) -> io::Result<bool> {
        let way = self.way.clone();
        let stop = move || way.stop.load(Relaxed);
        let Some((kind, job)) = removal.next(&self.service.scratch, stop)? else {
            return Ok(false);
        };
        let done = self.write(kind, job)?;
        Ok(removal.wrote(done))
    }

    fn write<T: Send + 'static>(
        &self,
        kind: squeal_store::StoreKind,
        job: Job<T>,
    ) -> io::Result<T> {
        let [main, code, lint] = &self.service.writers;
        let writer = match kind {
            Main => main,
            Code => code,
            Lint => lint,
        };
        match writer.submit(job) {
            Ok(ticket) => match ticket.wait_until(Instant::now() + ANSWER) {
                Completion::Committed(value) => Ok(value),
                Completion::RolledBack { error, .. } | Completion::Ambiguous(error) => Err(error),
            },
            Err(Rejected::Full(_) | Rejected::Closed(_)) => Err(io::ErrorKind::WouldBlock.into()),
        }
    }

    /// Take the clone's hour, or keep the one that is taken already.
    fn claim(&mut self) -> io::Result<bool> {
        let now = hooks::now().map_err(|_| io::Error::other("clock"))?;
        let own = self.taken;
        let job = Job::new("cleaner", Priority::Prune, move |tx| {
            let sql = "SELECT value FROM meta WHERE key='prune:last-at'";
            let last: Option<String> = tx.query_row(sql, [], |r| r.get(0)).optional()?;
            let last = last.and_then(|v| v.parse::<i64>().ok());
            // A mark ahead of the clock is no reason to never clean again.
            let fresh = last.is_some_and(|at| (0..HOUR.as_millis() as i64).contains(&(now - at)));
            if fresh && last != own {
                return Ok(false);
            }
            tx.execute(
                "INSERT INTO meta VALUES ('prune:last-at',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [now.to_string()],
            )?;
            Ok(true)
        });
        let claimed = self.write(Main, job.declared(Effect::no_result))?;
        self.taken = claimed.then_some(now);
        Ok(claimed)
    }

    /// The daemon still has something of it: an engine whose folder went away
    /// under it writes until its slot ends.
    fn held(&self, worktree: &Worktree) -> bool {
        let registry = self.service.registry.lock().unwrap();
        registry.stopping || registry.knows(worktree.root.as_ref())
    }

    /// Wait for a moment in which no test runs, no edit waits and no hook is
    /// under way. After an hour without one, tests may run beside a step.
    fn moment(&mut self) -> Result<(), Stopped> {
        loop {
            let service = self.service;
            let quiet = service.calls.load(Relaxed) == 0
                && (service.writers.iter().map(crate::writer::Writer::stats))
                    .all(|s| s.depth == 0 && !s.active);
            if quiet && service.registry.lock().unwrap().rests() {
                self.since = Instant::now();
                return Ok(());
            }
            if quiet && self.beside() {
                return Ok(());
            }
            self.rest(TICK)?;
        }
    }

    /// No moment was free for an hour.
    fn beside(&self) -> bool {
        self.since.elapsed() >= HOUR
    }

    /// As long as the step since `start` was.
    fn pause(&self, start: Instant) -> Result<(), Stopped> {
        self.rest(if self.beside() {
            BESIDE
        } else {
            start.elapsed()
        })
    }

    fn halted(&self) -> bool {
        self.way.stop.load(Relaxed)
    }

    fn going(&self) -> Result<(), Stopped> {
        if self.halted() { Err(Stopped) } else { Ok(()) }
    }

    fn rest(&self, pause: Duration) -> Result<(), Stopped> {
        let end = Instant::now() + pause;
        loop {
            if self.service.registry.lock().unwrap().stopping {
                return Err(Stopped);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            thread::sleep(left.min(TICK));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/service/cleaner.rs"]
mod tests;
