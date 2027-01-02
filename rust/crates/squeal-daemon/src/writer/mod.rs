//! Bounded, clone-local scratch writers. Rust jobs only, never a socket API.
mod ahead;
mod database;
#[cfg(test)]
pub(crate) mod proven;
mod queue;
pub(crate) mod reader;
pub mod recovery;
mod stored;
mod transaction;

pub(crate) use ahead::Ahead;
#[cfg(test)]
pub(crate) use database::steps;
pub(crate) use database::{busy, hook_until};
pub use database::{snapshot_unless, snapshot_until};
pub use queue::{CAPACITY, Stats};
pub use transaction::snapshot;
pub(crate) use transaction::{epoch, pinned};

use crate::{
    scratch::{Scratch, Start},
    took::{Part, part},
};
use database::Database;
use queue::{Entry, Queue};
use rusqlite::{Transaction, TransactionBehavior};
use squeal_store::StoreKind;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc,
};
use std::{
    fmt, io,
    panic::Location,
    thread,
    time::{Duration, Instant},
};
use transaction::Worker;

/// Selection among worktree heads only. Equal priorities keep arrival order.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Priority {
    Edit,
    Ledger,
    Reconcile,
    Prune,
}

use squeal_store::repos::TestFileRef;

/// The default is no proof. Only the journal and closed settlement operations
/// describe their entire write set. Never infer one from priority or row counts.
#[derive(Default)]
pub(crate) enum Effect {
    #[default]
    Unknown,
    /// Rows that no key or state of a file rests on: a session's, a turn's, a
    /// checkpoint's. Every read ends, the proof of each worktree stays. Does
    /// not write any shared input family or stamp.
    NoObservations,
    /// A shared CI upload can add results, not change a worktree's
    /// classifications. Only admission can also change shared inputs.
    Import {
        observations: bool,
    },
    Unchanged,
    Settlement,
    /// The end of a turn of this session, or its own: of no result, and nothing
    /// that was decoded for it is of use any longer.
    TurnEnded(String),
    /// Any row of the job's own worktree, and none of another's.
    Worktree,
    /// The same, and it checked them all.
    Verified,
    Files {
        dirty: Vec<TestFileRef>,
        inventory: Option<i64>,
    },
    /// The effect on the job's own worktree, and keys taken from others.
    Shared {
        own: Box<Effect>,
        taken: Vec<Taken>,
        step: Option<crate::inventory::replay::Step>,
    },
}

/// Another worktree, and its files whose keys and states were withdrawn. `None`
/// can be any of them. Each has no key now, so the next inventory there looks
/// at it again whatever the epoch says of its worktree (032-1031).
pub(crate) type Taken = (Arc<str>, Option<Vec<TestFileRef>>);

use crate::inventory::replay::History;

pub(crate) struct Before<'a> {
    pub verified: bool,
    pub history: Option<&'a History>,
}

type Mutation<T> =
    dyn Fn(&Transaction<'_>, Before<'_>, &mut Effect) -> rusqlite::Result<Option<T>> + Send;
type Apply<T> = dyn Fn(&Transaction<'_>) -> rusqlite::Result<Option<T>> + Send;

/// Capture immutable owned inputs. No transaction control, waits, schema or
/// connection changes, external effects or acknowledgements inside `apply`.
pub struct Job<T> {
    root: Arc<str>,
    /// Where the job was made, for the line of a long write.
    from: &'static Location<'static>,
    priority: Priority,
    result: Option<Arc<std::sync::OnceLock<Instant>>>,
    behavior: TransactionBehavior,
    guard: Option<Box<Apply<T>>>,
    apply: Box<Mutation<T>>,
    signal: Option<Arc<dyn Signal>>,
    /// The results that `apply` stores, for the other worktrees, and whether
    /// this one has more to run.
    stores: (Vec<(TestFileRef, String)>, bool),
}

/// Who hears of the commit of a job, on the writer's thread. No waits.
pub(crate) trait Signal: Send + Sync {
    fn committed(&self);
}
/// A shared generation that a commit advances.
impl Signal for AtomicU64 {
    fn committed(&self) {
        self.fetch_add(1, Ordering::Release);
    }
}

impl Effect {
    /// Of no recorded result, key, witness or inventory.
    pub fn no_result() -> Self {
        Self::Files {
            dirty: vec![],
            inventory: None,
        }
    }

    pub fn and_taken(
        self,
        taken: Vec<Taken>,
        step: Option<crate::inventory::replay::Step>,
    ) -> Self {
        if taken.is_empty() && step.is_none() {
            return self;
        }
        Self::Shared {
            own: Box::new(self),
            taken,
            step,
        }
    }

    /// Whether every result and key of `wt` is as it was.
    pub fn spares(&self, root: &str, wt: &str) -> bool {
        match self {
            Self::Unchanged | Self::Settlement | Self::TurnEnded(_) => true,
            Self::Unknown | Self::NoObservations | Self::Import { .. } => false,
            Self::Shared { own, taken, .. } => {
                own.spares(root, wt) && taken.iter().all(|(id, _)| **id != *wt)
            }
            Self::Files { dirty, inventory } if root == wt => {
                dirty.is_empty() && inventory.is_none()
            }
            _ => root != wt,
        }
    }

    /// Whether it says that keys or states of `wt` can be other ones now.
    #[cfg(all(debug_assertions, any(test, feature = "dev-harness")))]
    fn classifies(&self, root: &str, wt: &str) -> bool {
        match self {
            Self::NoObservations | Self::Import { .. } => false,
            Self::Shared { own, taken, .. } => {
                own.classifies(root, wt) || taken.iter().any(|(id, _)| **id == *wt)
            }
            _ => !self.spares(root, wt),
        }
    }
}

impl<T> Job<T> {
    pub(crate) fn worktree(&self) -> Arc<str> {
        self.root.clone()
    }

    /// Its name in a line of the log.
    fn kind(&self) -> &'static str {
        match self.priority {
            _ if self.result.is_some() => "results",
            Priority::Edit => "edit",
            Priority::Ledger => "ledger",
            Priority::Reconcile => "reconcile",
            Priority::Prune => "prune",
        }
    }

    #[track_caller]
    pub fn new(
        root: impl Into<Arc<str>>,
        priority: Priority,
        apply: impl Fn(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    ) -> Self {
        Self::conditional(root, priority, move |tx| apply(tx).map(Some))
    }

    #[track_caller]
    pub(crate) fn journal(
        root: impl Into<Arc<str>>,
        priority: Priority,
        apply: impl Fn(&Transaction<'_>, bool) -> rusqlite::Result<(T, Effect)> + Send + 'static,
    ) -> Self {
        Self::with_history(root, priority, move |tx, before| apply(tx, before.verified))
    }

    #[track_caller]
    pub(crate) fn with_history(
        root: impl Into<Arc<str>>,
        priority: Priority,
        apply: impl Fn(&Transaction<'_>, Before<'_>) -> rusqlite::Result<(T, Effect)> + Send + 'static,
    ) -> Self {
        Self::mutation(
            root,
            priority,
            Box::new(move |tx, before, effect| {
                let (value, changes) = apply(tx, before)?;
                *effect = changes;
                Ok(Some(value))
            }),
        )
    }

    pub(crate) fn settlement(self) -> Self
    where
        T: 'static,
    {
        self.declared(|| Effect::Settlement)
    }

    pub(crate) fn no_observations(self) -> Self
    where
        T: 'static,
    {
        self.declared(|| Effect::NoObservations)
    }

    /// The caller proves what `apply` can touch.
    pub(crate) fn declared(mut self, touches: impl Fn() -> Effect + Send + 'static) -> Self
    where
        T: 'static,
    {
        let apply = self.apply;
        self.apply = Box::new(move |tx, before, effect| {
            let value = apply(tx, before, effect)?;
            *effect = touches();
            Ok(value)
        });
        self
    }

    /// Run a read-only proof before any mutation. Some(value) commits a
    /// no-op with that result; None continues to the uncached apply stage.
    #[track_caller]
    pub(crate) fn guarded(
        root: impl Into<Arc<str>>,
        priority: Priority,
        guard: impl Fn(&Transaction<'_>) -> rusqlite::Result<Option<T>> + Send + 'static,
        apply: impl Fn(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    ) -> Self {
        let mut job = Self::new(root, priority, apply);
        job.guard = Some(Box::new(guard));
        job
    }

    /// None requests rollback of superseded work. Only a proven rollback
    /// returns Interrupted, never an apply, commit or rollback failure.
    #[track_caller]
    pub(crate) fn conditional(
        root: impl Into<Arc<str>>,
        priority: Priority,
        apply: impl Fn(&Transaction<'_>) -> rusqlite::Result<Option<T>> + Send + 'static,
    ) -> Self {
        Self::mutation(root, priority, Box::new(move |tx, _, _| apply(tx)))
    }

    #[track_caller]
    fn mutation(root: impl Into<Arc<str>>, priority: Priority, apply: Box<Mutation<T>>) -> Self {
        Self {
            root: root.into(),
            from: Location::caller(),
            priority,
            result: None,
            behavior: TransactionBehavior::Immediate,
            guard: None,
            apply,
            signal: None,
            stores: Default::default(),
        }
    }

    pub(crate) fn result_commit(mut self, stamp: &Arc<std::sync::OnceLock<Instant>>) -> Self {
        self.result = Some(stamp.clone());
        self
    }

    /// Tell the other worktrees of these results, each with its key, after the
    /// commit (032-1085).
    pub(crate) fn stores(mut self, files: Vec<(TestFileRef, String)>, more: bool) -> Self {
        self.stores = (files, more);
        self
    }

    /// Told after commit, even if the submitter has already retired and
    /// dropped the ticket.
    pub(crate) fn signal_commit(mut self, signal: Arc<dyn Signal>) -> Self {
        self.signal = Some(signal);
        self
    }

    /// Only for proven reads. A lock upgrade inside `apply` cannot retry BEGIN.
    pub(crate) fn deferred(mut self) -> Self {
        self.behavior = TransactionBehavior::Deferred;
        self
    }
}

impl<T> fmt::Debug for Job<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Job")
            .field("root", &self.root)
            .field("priority", &self.priority)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub enum Completion<T> {
    Committed(T),
    /// Nothing applied. Caller owns retry policy, including whether to retry.
    RolledBack {
        job: Job<T>,
        error: io::Error,
    },
    /// Never replay. Fence the worktree and restore from durable evidence.
    Ambiguous(io::Error),
}

#[derive(Debug)]
pub enum Rejected<T> {
    Full(T),
    Closed(T),
}

/// A one-shot reply. Dropping it does not cancel the accepted write.
#[must_use]
#[derive(Debug)]
pub struct Ticket<T>(mpsc::Receiver<Completion<T>>, Arc<AtomicBool>);

/// How long a write that has begun may still answer after its caller's
/// deadline. The largest one measured holds the store for 5 s (032-546).
const ANSWER: Duration = Duration::from_secs(30);

#[cfg(not(test))]
fn answer() -> Duration {
    ANSWER
}
#[cfg(test)]
thread_local! {
    // For writes awaited on this thread. Zero: a reply lost at the deadline.
    pub(crate) static ANSWER_BY: std::cell::Cell<Duration> = const { std::cell::Cell::new(ANSWER) };
}
#[cfg(test)]
fn answer() -> Duration {
    ANSWER_BY.get()
}

impl<T> Ticket<T> {
    /// Stop polling after the first `Some`.
    pub fn poll(&mut self) -> Option<Completion<T>> {
        match self.0.try_recv() {
            Ok(value) => Some(value),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Self::lost()),
        }
    }

    /// Consume a queued reply even at the deadline. Timing out does not
    /// cancel an accepted job or prove a rollback: never replay it.
    pub fn wait_until(self, deadline: Instant) -> Completion<T> {
        let left = deadline.saturating_duration_since(Instant::now());
        match part(Part::Stored, || self.0.recv_timeout(left)) {
            Ok(value) => value,
            Err(mpsc::RecvTimeoutError::Disconnected) => Self::lost(),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                Completion::Ambiguous(io::ErrorKind::TimedOut.into())
            }
        }
    }

    /// None: the write had not begun by `deadline` and now never will, so
    /// nothing is stored. One that has begun is waited for past the deadline:
    /// only its answer says what is stored.
    pub(crate) fn settle(self, deadline: Instant) -> Option<Completion<T>> {
        let left = deadline.saturating_duration_since(Instant::now());
        match part(Part::Stored, || self.0.recv_timeout(left)) {
            Ok(value) => Some(value),
            Err(mpsc::RecvTimeoutError::Disconnected) => Some(Self::lost()),
            #[cfg(test)]
            Err(_) if answer().is_zero() => Some(Self::lost()),
            Err(_) if !self.1.swap(true, Ordering::AcqRel) => None,
            Err(_) => Some(self.wait_until(Instant::now() + answer())),
        }
    }

    /// `settle`, for a caller whose deadline another thread can bring forward.
    pub(crate) fn settle_unless(
        self,
        over: &AtomicBool,
        deadline: Instant,
    ) -> Option<Completion<T>> {
        const LOOK: Duration = Duration::from_millis(5);
        while !over.load(Ordering::Acquire) {
            let left = deadline.saturating_duration_since(Instant::now());
            match part(Part::Stored, || self.0.recv_timeout(left.min(LOOK))) {
                Ok(value) => return Some(value),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Some(Self::lost()),
                Err(_) if left.is_zero() => break,
                Err(_) => (),
            }
        }
        self.settle(Instant::now())
    }

    fn lost() -> Completion<T> {
        Completion::Ambiguous(io::Error::other("writer reply lost"))
    }
}

/// Cloneable submission handle. Only `Writers` owns shutdown.
#[derive(Clone)]
pub struct Writer(Arc<Queue>, Option<[std::sync::Weak<Queue>; 2]>);

impl Writer {
    pub fn code(&self) -> Option<Self> {
        Some(Self(self.1.as_ref()?[0].upgrade()?, None))
    }
    pub(crate) fn lint(&self) -> Option<Self> {
        Some(Self(self.1.as_ref()?[1].upgrade()?, None))
    }
    pub fn submit<T: Send + 'static>(&self, job: Job<T>) -> Result<Ticket<T>, Rejected<Job<T>>> {
        self.0.enqueue(job, |job| {
            let (send, receive) = mpsc::sync_channel(1);
            // Taken once, by the writer that begins or the caller that leaves.
            let begun = Arc::new(AtomicBool::new(false));
            let ticket = Ticket(receive, begun.clone());
            let entry = Entry {
                root: job.root.clone(),
                priority: job.priority,
                queued: Instant::now(),
                run: Box::new(move |worker| {
                    if begun.swap(true, Ordering::AcqRel) {
                        return worker.queue.cancelled();
                    }
                    let signal = job.signal.clone();
                    let reply = worker.execute(job);
                    if let Some(signal) = signal
                        && matches!(reply, Completion::Committed(_))
                    {
                        signal.committed();
                    }
                    // A retired caller may have dropped the ticket. Still commit once.
                    let _ = send.send(reply);
                }),
            };
            (entry, ticket)
        })
    }

    /// Stop the old producer first. Completion proves every earlier job for
    /// this worktree finished, not that any particular job committed.
    pub fn fence(&self, root: &str) -> Result<Ticket<()>, Rejected<()>> {
        self.0.enqueue((), |_| {
            let (send, receive) = mpsc::sync_channel(1);
            let entry = Entry {
                root: root.into(),
                priority: Priority::Edit,
                queued: Instant::now(),
                run: Box::new(move |worker| {
                    worker.queue.fenced();
                    let _ = send.send(Completion::Committed(()));
                }),
            };
            (entry, Ticket(receive, Arc::default()))
        })
    }

    /// Rings after each job of any worktree, for as long as the bell lives.
    pub(crate) fn attach(&self, bell: &Arc<crate::bell::Bell>) {
        self.0.attach(bell);
    }

    pub(crate) fn stored(&self) -> &stored::Board {
        self.0.stored()
    }

    /// Moves with each job that gets the store and while a statement works.
    pub(crate) fn beats(&self) -> u64 {
        self.0.beats().load(Ordering::Relaxed)
    }

    pub fn stats(&self) -> Stats {
        self.0.stats()
    }

    /// How many commits for this worktree have changed a row of this store.
    pub(crate) fn changed(&self, root: &str) -> u64 {
        self.0.changed(root)
    }

    /// One write has held this store past every answer worth waiting for.
    pub(crate) fn stuck(&self) -> bool {
        let stats = self.0.stats();
        stats.active && stats.since.is_some_and(|t| t.elapsed() > answer())
    }
}

struct Owner {
    kind: StoreKind,
    writer: Writer,
    thread: thread::JoinHandle<io::Result<()>>,
}

/// Open under the clone lifetime guard. Drain and join before releasing it.
pub struct Writers(Vec<Owner>);

impl Writers {
    pub fn open(scratch: &Scratch) -> io::Result<Self> {
        Self::open_while(scratch, || false)
    }

    /// Tries again while another process holds a store's lock and `wait` says
    /// so (032-592). Each attempt checks the path anew, so it ends with the
    /// clone.
    pub(crate) fn open_while(scratch: &Scratch, wait: impl Fn() -> bool) -> io::Result<Self> {
        let mut owners = Self(Vec::new());
        let mut start = Start::new(scratch, None);
        for kind in StoreKind::ALL {
            let store = Database::new(scratch, kind)?;
            let open = || {
                let db = store.jobs(true)?;
                Ok((db, transaction::Fence::register(scratch, &store)?))
            };
            let (db, fence) = loop {
                match open() {
                    Err(e) if database::busy(&e) && wait() => {
                        thread::sleep(Duration::from_millis(20))
                    }
                    opened => break opened,
                }
            }
            .map_err(|e: io::Error| {
                io::Error::new(e.kind(), format!("{}: {e}", kind.file_name()))
            })?;
            start.done(&format!("opening {}", kind.file_name()));
            let writer = Writer(Arc::default(), None);
            let queue = writer.0.clone();
            let thread = thread::Builder::new()
                .name(format!("writer-{}", kind.file_name()))
                .spawn(move || {
                    queue.run(Worker {
                        fence,
                        store,
                        db: Some(db),
                        queue: &queue,
                        rested: None,
                    })
                })?;
            owners.0.push(Owner {
                kind,
                writer,
                thread,
            });
        }
        let sides =
            [StoreKind::Code, StoreKind::Lint].map(|kind| Arc::downgrade(&owners.writer(kind).0));
        for owner in &mut owners.0 {
            if owner.kind == StoreKind::Main {
                owner.writer.1 = Some(sides.clone());
            }
        }
        Ok(owners)
    }

    pub fn writer(&self, kind: StoreKind) -> Writer {
        self.0
            .iter()
            .find(|o| o.kind == kind)
            .expect("all stores open")
            .writer
            .clone()
    }

    pub fn close(mut self) -> io::Result<()> {
        self.drain()
    }

    fn drain(&mut self) -> io::Result<()> {
        for owner in &self.0 {
            owner.writer.0.close();
        }
        let mut result = Ok(());
        for owner in self.0.drain(..) {
            let joined = owner
                .thread
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("writer thread panicked")));
            result = result.and(joined);
        }
        result
    }
}

impl Drop for Writers {
    fn drop(&mut self) {
        // Startup failure and unwinding must not detach earlier writers.
        if let Err(error) = self.drain() {
            eprintln!("scratch writer shutdown: {error}");
        }
    }
}

#[cfg(test)]
#[path = "../../tests/writer/settle.rs"]
mod tests;
