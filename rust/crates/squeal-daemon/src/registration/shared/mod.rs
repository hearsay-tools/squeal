//! Spec 018 D14. The engine publishes a cheap snapshot. A single clone
//! reader owns git, retry timers, decoding, key proofs and writer requests.
mod choose;
mod git;
mod reuse;
mod take;
use super::{Owner, Pool, analysis::ListsView, epoch, notes};
use crate::{
    journal::queue::{Request, Step},
    scratch::Scratch,
    writer::{self, Job, Priority, Writer},
};
use squeal_engine::assembly::WorktreeEngine;
use squeal_json::Value;
use squeal_scheduler::RunId;
use squeal_store::{StoreKind, repos::TestFileRef};
use squeal_worktree::WorktreeEnv;
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    io,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Reader(Mutex<Option<Worker>>);
struct Worker {
    inbox: Arc<Inbox>,
    join: thread::JoinHandle<()>,
}
#[derive(Default)]
struct Inbox(Mutex<Queue>, Condvar);
#[derive(Default)]
struct Queue {
    roots: HashMap<String, Pending>,
    closed: bool,
}
struct Pending {
    input: Arc<Input>,
    due: Option<Instant>,
    first: Option<Instant>,
    retry: Option<Instant>,
}
struct Input {
    id: String,
    env: Arc<WorktreeEnv>,
    head: String,
    prefix: String,
    lists: ListsView,
    every: Duration,
    window: Duration,
    stop: Arc<AtomicBool>,
    // Only the reader locks this. One cache lifetime per registration, head and prefix.
    last: Arc<Mutex<reuse::Last>>,
    running: Arc<Mutex<HashSet<TestFileRef>>>,
}
impl Input {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
}
#[derive(Default)]
pub(super) struct Subscription {
    inbox: Option<(Arc<Inbox>, String)>,
    /// The files that run now, and the runs that said so.
    running: Arc<Mutex<HashSet<TestFileRef>>>,
    runs: Vec<(RunId, usize)>,
}
impl Drop for Subscription {
    fn drop(&mut self) {
        self.remove();
    }
}
impl Subscription {
    /// At each step of the engine, so it asks for the files only if a run
    /// began or a file ended.
    pub fn runs(&mut self, e: &WorktreeEngine) {
        if self.inbox.is_some() && !e.runs_left().eq(self.runs.iter().copied()) {
            self.runs = e.runs_left().collect();
            *self.running.lock().unwrap() = e.running_files().cloned().collect();
        }
    }
    fn remove(&mut self) {
        if let Some((inbox, id)) = self.inbox.take() {
            if let Some(p) = inbox.0.lock().unwrap().roots.remove(&id) {
                p.input.stop.store(true, Ordering::Release);
            }
            inbox.1.notify_one();
        }
    }
    pub fn update(&mut self, owner: &Owner, e: &WorktreeEngine, lists: ListsView, inventory: bool) {
        let policy = e.status_view().policy();
        let shared = policy.policy.get("shared").unwrap_or(&Value::Null);
        let head = e.ledger().head().and_then(|h| h.head.as_deref());
        let (Some(prefix), Some(head)) = (shared["ref"].as_str(), head) else {
            self.remove();
            return;
        };
        if !inventory && self.inbox.is_none() {
            return;
        }
        let pool = &owner.pool;
        let id = &owner.id;
        let inbox = match &self.inbox {
            Some((inbox, _)) => inbox.clone(),
            None => {
                let mut lane = pool.shared.0.lock().unwrap();
                if lane.is_none() {
                    match Worker::start(pool) {
                        Ok(worker) => *lane = Some(worker),
                        Err(e) => {
                            pool.scratch
                                .log(id, &format!("CI results: reader could not start: {e}"));
                            return;
                        }
                    }
                }
                let inbox = lane.as_ref().unwrap().inbox.clone();
                self.inbox = Some((inbox.clone(), id.clone()));
                inbox
            }
        };
        let mut queue = inbox.0.lock().unwrap();
        let prev = queue.roots.get(id);
        let same = prev.filter(|p| p.input.head == head && p.input.prefix == prefix);
        let stop = same.map_or_else(
            || {
                if let Some(p) = prev {
                    p.input.stop.store(true, Ordering::Release);
                }
                Arc::default()
            },
            |p| p.input.stop.clone(),
        );
        let seconds = |name: &str, d: u64| {
            Duration::from_secs(
                shared["lookAgain"][name]
                    .as_i64()
                    .and_then(|n| u64::try_from(n).ok())
                    .unwrap_or(d)
                    .min(31_536_000),
            )
        };
        let input = Arc::new(Input {
            id: id.clone(),
            env: e.analysis_environment().0,
            head: head.into(),
            prefix: prefix.into(),
            lists,
            last: same.map(|p| p.input.last.clone()).unwrap_or_default(),
            running: self.running.clone(),
            stop,
            every: seconds("everySeconds", 30).max(Duration::from_secs(1)),
            window: seconds("forSeconds", 600),
        });
        let now = Instant::now();
        let first = same.and_then(|p| p.first).unwrap_or(now);
        let due = if same.is_none() {
            now
        } else {
            (now + Duration::from_millis(500)).min(first + Duration::from_secs(2))
        };
        let retry = same.and_then(|p| p.retry);
        queue.roots.insert(
            id.clone(),
            Pending {
                input,
                due: Some(due),
                first: Some(first),
                retry,
            },
        );
        inbox.1.notify_one();
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        if let Some(worker) = self.0.get_mut().unwrap().take() {
            let inbox = worker.inbox;
            {
                let mut queue = inbox.0.lock().unwrap();
                queue.closed = true;
                for p in queue.roots.values() {
                    p.input.stop.store(true, Ordering::Release);
                }
            }
            inbox.1.notify_one();
            let _ = worker.join.join();
        }
    }
}
struct Context {
    scratch: Scratch,
    writer: Writer,
}
impl Worker {
    fn start(pool: &Pool) -> io::Result<Self> {
        let inbox = Arc::new(Inbox::default());
        let queue = inbox.clone();
        let ctx = Context {
            scratch: pool.scratch.clone(),
            writer: pool.writer.clone(),
        };
        let join = thread::Builder::new()
            .name("shared-results".into())
            .spawn(move || {
                let mut reader = choose::Search::default();
                while let Some((input, worktrees)) = queue.next() {
                    let work = Work {
                        ctx: &ctx,
                        input: &input,
                        worktrees,
                        again: Cell::default(),
                    };
                    let retry = reader.look(&work);
                    if !input.stopped()
                        && let Some(p) = queue.0.lock().unwrap().roots.get_mut(&input.id)
                    {
                        p.retry = retry;
                    }
                }
            })?;
        Ok(Self { inbox, join })
    }
}
impl Inbox {
    /// With the number of worktrees that the one reader serves.
    fn next(&self) -> Option<(Arc<Input>, u32)> {
        let mut q = self.0.lock().unwrap();
        while !q.closed {
            let next = q
                .roots
                .values_mut()
                .filter_map(|p| p.due.into_iter().chain(p.retry).min().map(|at| (at, p)))
                .min_by_key(|(at, _)| *at);
            let Some((at, p)) = next else {
                q = self.1.wait(q).unwrap();
                continue;
            };
            let wait = at.saturating_duration_since(Instant::now());
            if wait.is_zero() {
                p.first = None;
                p.due = None;
                p.retry = None;
                let input = p.input.clone();
                return Some((input, u32::try_from(q.roots.len()).unwrap_or(u32::MAX)));
            }
            q = self.1.wait_timeout(q, wait).unwrap().0;
        }
        None
    }
}
struct Work<'a> {
    ctx: &'a Context,
    input: &'a Input,
    worktrees: u32,
    /// When to look again for the files that wait for the next take.
    again: Cell<Option<Instant>>,
}
impl Work<'_> {
    fn read<T>(
        &self,
        f: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<T>,
    ) -> io::Result<T> {
        writer::snapshot(&self.ctx.scratch, StoreKind::Main, f)
    }
    fn write(&self, job: Job<()>) -> io::Result<()> {
        let mut request = Request::new(job);
        while !self.input.stopped() {
            match request.poll(&self.ctx.writer)? {
                Step::Pending(next) => request = next,
                Step::Committed(()) => return Ok(()),
            }
            thread::sleep(Duration::from_millis(2));
        }
        Err(io::ErrorKind::Interrupted.into())
    }
    fn note(&self, line: &str) {
        let message = format!("CI results: {line}");
        if let Err(e) = notes::add(&self.input.id, &message, Some("shared"), None, None)
            .and_then(|job| self.write(job))
            && !self.input.stopped()
        {
            self.ctx
                .scratch
                .log(&self.input.id, &format!("{message} ({e})"));
        }
    }
}
