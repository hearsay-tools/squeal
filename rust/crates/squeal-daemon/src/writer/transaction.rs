use super::{Completion, Effect, Job, database::Database, queue::Queue};
use crate::scratch::Held;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use std::{io, thread};

#[cfg(all(debug_assertions, any(test, feature = "dev-harness")))]
mod proof;
mod rest;

pub(super) struct Worker<'a> {
    pub store: Database,
    pub fence: Option<Arc<Fence>>,
    pub db: Option<Connection>,
    pub queue: &'a Queue,
    /// The store's file when this writer last began to rest.
    pub rested: Option<rest::File>,
}

impl Worker<'_> {
    pub fn execute<T>(&mut self, job: Job<T>) -> Completion<T> {
        if self.db.is_none() {
            match self.store.jobs(false) {
                Ok(db) => {
                    crate::inventory::forget();
                    self.db = Some(db);
                    self.watch();
                }
                Err(error) => {
                    let reply = Completion::RolledBack { job, error };
                    self.queue.finished(&reply);
                    return reply;
                }
            }
        }
        let guarded = job.guard.is_some();
        let reply = self.run(job);
        if !matches!(reply, Completion::Committed(_)) {
            if let Some(f) = &self.fence {
                f.invalidate();
            }
            crate::inventory::witness::clear();
        }
        // Only a conditional job returning None and a successful ROLLBACK
        // can produce Interrupted here. SQLite errors are wrapped as Other.
        if matches!(&reply, Completion::RolledBack { error, .. } if error.kind() == io::ErrorKind::Interrupted)
        {
            self.queue.cancelled();
            return reply;
        }
        // Never leak failed transaction or connection state to a peer.
        if !matches!(reply, Completion::Committed(_)) {
            self.db.take();
        } else if guarded
            && let Err(error) = self
                .db
                .as_mut()
                .unwrap()
                .authorizer(None::<fn(AuthContext<'_>) -> Authorization>)
        {
            // The job already committed. Retire this handle, never replay it.
            eprintln!("clearing scratch writer authorizer: {error}");
            self.db.take();
        }
        self.queue.finished(&reply);
        reply
    }

    /// A statement that still works is progress, however long it takes.
    pub fn watch(&mut self) {
        let beats = self.queue.beats();
        let beat = move || {
            beats.fetch_add(1, Ordering::Relaxed);
            false
        };
        if let Some(db) = &mut self.db
            && let Err(e) = db.progress_handler(1000, Some(beat))
        {
            eprintln!("watching the writer: {e}");
        }
    }

    fn run<T>(&mut self, mut job: Job<T>) -> Completion<T> {
        let db = self.db.as_mut().unwrap();
        if job.guard.is_some()
            && let Err(e) = db.authorizer(Some(authorize))
        {
            return Completion::RolledBack {
                job,
                error: io::Error::other(e),
            };
        }
        let before = db.total_changes();
        let fence = self.fence.as_deref();
        // No SQLite connection sees that a copy was put in the file's place.
        if let (Some(f), Some(file)) = (fence, self.rested.take())
            && rest::File::of(db) != Some(file)
        {
            f.invalidate();
        }
        let epoch = fence.and_then(Fence::sample);
        let tx = match begin(db, self.queue, job.behavior) {
            Ok(tx) => tx,
            Err(error) => {
                self.store.observe(&error);
                return Completion::RolledBack { job, error };
            }
        };
        let start = Instant::now();
        self.queue.beats().fetch_add(1, Ordering::Relaxed);
        let mut effect = Effect::Unknown;
        let mut proven = false;
        let version = fence.and_then(|_| data_version(db));
        // A TEMP trigger can expand even a contact-only write. The same
        // schema proof gates both narrow SQL and the successor epoch.
        let trusted = epoch.as_ref().and_then(|_| schema(&tx));
        let epoch = epoch.filter(|prior| {
            trusted.is_some()
                && fence
                    .and_then(Fence::sample)
                    .is_some_and(|now| Arc::ptr_eq(prior, &now))
        });
        let result = self.store.validate(&tx).and_then(|_| {
            catch_unwind(AssertUnwindSafe(|| -> rusqlite::Result<_> {
                if let Some(guard) = &job.guard {
                    let read = QueryOnly::enter(&tx)?;
                    let result = scoped(fence, epoch.clone(), &tx, || guard(&tx));
                    read.finish()?;
                    if let Some(value) = result? {
                        effect = Effect::Unchanged;
                        return Ok(Some(value));
                    }
                }
                // RETURNING exposes writes before total_changes moves. Never
                // pin the epoch across any part of the arbitrary SQL stage.
                let verified = epoch
                    .as_ref()
                    .is_some_and(|prior| prior.verified.contains(&job.root) && version.is_some());
                proven = verified;
                #[cfg(all(debug_assertions, any(test, feature = "dev-harness")))]
                let inputs = epoch
                    .as_ref()
                    .map(|_| crate::inventory::replay::digest(&tx, &job.root))
                    .transpose()?;
                #[cfg(all(debug_assertions, any(test, feature = "dev-harness")))]
                let markers = proof::before(&tx, epoch.as_deref())?;
                // Only the immutable chain *before* this job. Never expose a
                // pinned epoch or a cache of the transaction's current rows.
                let history = epoch
                    .as_ref()
                    .filter(|_| version.is_some())
                    .map(|e| e.shared.as_ref());
                let before = super::Before { verified, history };
                let value = (job.apply)(&tx, before, &mut effect)?;
                #[cfg(all(debug_assertions, any(test, feature = "dev-harness")))]
                if let Some(inputs) = inputs
                    && !matches!(
                        effect,
                        Effect::Unknown
                            | Effect::Import { observations: true }
                            | Effect::Shared { step: Some(_), .. }
                    )
                {
                    let after = crate::inventory::replay::digest(&tx, &job.root)?;
                    let replaces_inventory = matches!(
                        effect,
                        Effect::Verified
                            | Effect::Files {
                                inventory: Some(_),
                                ..
                            }
                    );
                    assert!(
                        inputs.shared == after.shared
                            && (replaces_inventory
                                || inputs.own_withdrawal == after.own_withdrawal),
                        "writer job changed shared observations without a growth step"
                    );
                }
                #[cfg(all(debug_assertions, any(test, feature = "dev-harness")))]
                proof::after(&tx, markers, &job.root, &effect)?;
                Ok(value)
            }))
            .map_err(|_| {
                let panic = crate::panics::caught().unwrap_or_else(|| "panicked".into());
                io::Error::other(format!("writer job {panic}"))
            })?
            .map_err(io::Error::other)
        });
        let epoch = epoch.filter(|_| schema(&tx) == trusted);
        let before_commit = Instant::now();
        // Keep the handle on COMMIT failure. A successful explicit ROLLBACK
        // is proof. Autocommit alone cannot distinguish commit from abort.
        let error = match result {
            Err(error) => error,
            Ok(None) => io::ErrorKind::Interrupted.into(),
            Ok(Some(value)) => match fence.map_or_else(
                || tx.execute_batch("COMMIT"),
                |f| f.commit(&tx, version, epoch, &job.root, effect),
            ) {
                Ok(()) => {
                    let committed = Instant::now();
                    if let Some(stamp) = &job.result {
                        let _ = stamp.set(committed);
                    }
                    let (stored, more) = std::mem::take(&mut job.stores);
                    self.queue.stored().post(&job.root, stored, more);
                    let (whole, rows) = (committed - start, db.total_changes() - before);
                    self.queue.record(&job, whole, rows, false);
                    if matches!(job.behavior, TransactionBehavior::Immediate) {
                        let held = Held {
                            store: self.store.kind,
                            kind: job.kind(),
                            from: job.from,
                            proven,
                            whole,
                            commit: committed - before_commit,
                            rows,
                        };
                        self.store.scratch.log_held(&job.root, &held);
                    }
                    return Completion::Committed(value);
                }
                Err(error) => io::Error::other(error),
            },
        };
        let rollback = tx.rollback();
        self.store.observe(&error);
        self.queue.record(&job, start.elapsed(), 0, true);
        match rollback {
            Ok(()) => Completion::RolledBack { job, error },
            Err(rollback) => {
                Completion::Ambiguous(io::Error::other(format!("{error}; rollback: {rollback}")))
            }
        }
    }

    /// The next hook can still use what the last one read.
    pub fn warm(&self) -> bool {
        self.fence.as_ref().is_some_and(|f| f.warm())
    }

    pub fn shrink(&mut self) -> rusqlite::Result<Option<bool>> {
        let Some(db) = &self.db else { return Ok(None) };
        let trust = self.fence.as_ref().map(|f| f.rest(db));
        #[cfg(test)]
        rest::tests::at(rest::tests::Step::CleanUp);
        crate::inventory::witness::clear();
        let start = Instant::now();
        let checkpoint = db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0));
        self.store
            .scratch
            .log_merged(self.store.kind, start.elapsed());
        db.execute_batch("PRAGMA shrink_memory")?;
        let checkpoint = checkpoint.map(Some)?;
        #[cfg(test)]
        rest::tests::at(rest::tests::Step::End);
        self.rested = rest::File::of(db);
        if let (Some(f), Some(trust), Some(_)) = (&self.fence, trust, &self.rested) {
            f.rested(db, trust);
        }
        Ok(checkpoint)
    }

    /// The last connection to a store puts its write-ahead log into its file.
    /// For the main store that is the one of the fence.
    pub fn close(self) -> io::Result<()> {
        let start = Instant::now();
        let closed = self.db.map_or(Ok(()), Connection::close);
        drop(self.fence);
        let part = format!("closing {}", self.store.kind.file_name());
        let scratch = &self.store.scratch;
        scratch.log_stop(None, &part, start.elapsed());
        closed.map_err(|(_, e)| io::Error::other(e))
    }
}

// rusqlite needs &mut Connection to install its authorizer, before BEGIN.
// Each writer owns a dedicated thread. Restrict preparation only during a
// guard, even when no epoch is available. Latch denials across caught errors.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Normal,
    Guard,
    Denied,
}
thread_local! {
    static MODE: std::cell::Cell<Mode> = const { std::cell::Cell::new(Mode::Normal) };
}

fn authorize(ctx: AuthContext<'_>) -> Authorization {
    use AuthAction::*;
    if MODE.get() == Mode::Normal
        || matches!(
            ctx.action,
            Select
                | Read { .. }
                | Function { .. }
                | Recursive
                | Pragma {
                    pragma_name: "schema_version" | "query_only",
                    pragma_value: None
                }
        )
    {
        Authorization::Allow
    } else {
        MODE.set(Mode::Denied);
        Authorization::Deny
    }
}

struct QueryOnly<'a>(&'a Connection);

impl<'a> QueryOnly<'a> {
    fn enter(db: &'a Connection) -> rusqlite::Result<Self> {
        db.execute_batch("PRAGMA query_only=ON")?;
        MODE.set(Mode::Guard);
        Ok(Self(db))
    }

    fn finish(self) -> rusqlite::Result<()> {
        let mode = MODE.replace(Mode::Normal);
        self.0.execute_batch("PRAGMA query_only=OFF")?;
        if mode == Mode::Denied {
            return Err(rusqlite::Error::InvalidQuery);
        }
        Ok(())
    }
}

impl Drop for QueryOnly<'_> {
    fn drop(&mut self) {
        if MODE.replace(Mode::Normal) != Mode::Normal
            && let Err(e) = self.0.execute_batch("PRAGMA query_only=OFF")
        {
            // Unwinding. Worker::execute discards this failed connection.
            eprintln!("restoring scratch writer after guard panic: {e}");
        }
    }
}

// No SQLite busy handler inside a transaction. Measure actual lock contention
// separately from queue delay and the time spent executing the batch.
fn begin<'a>(
    db: &'a Connection,
    queue: &Queue,
    behavior: TransactionBehavior,
) -> io::Result<Transaction<'a>> {
    for delay in [1, 2, 4, 8, 16, 32, 0] {
        let started = Instant::now();
        match Transaction::new_unchecked(db, behavior) {
            Ok(tx) => return Ok(tx),
            Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => {
                if delay > 0 {
                    thread::sleep(Duration::from_millis(delay));
                }
                queue.busy(started.elapsed());
                if delay == 0 {
                    return Err(io::Error::new(io::ErrorKind::WouldBlock, e));
                }
            }
            Err(e) => return Err(io::Error::other(e)),
        }
    }
    unreachable!()
}

// data_version is connection-local. Neither a newly opened snapshot nor a
// reopened writer can compare it to a prior sample. Keep one query-only
// observer for the Main writer lifetime. A change replaces the entire epoch,
// including on rollback, before the next job or acknowledgement. Snapshots
// racing a commit can only populate their original, now detached epoch.
use crate::{scratch::Scratch, test_news::cache::Epoch};
use squeal_store::StoreKind;
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, Weak},
};

static MAIN: LazyLock<Mutex<HashMap<String, Weak<Fence>>>> = LazyLock::new(Default::default);

pub(super) struct Fence {
    path: String,
    observer: Mutex<(Connection, Option<i64>, Arc<Epoch>)>,
}

fn data_version(db: &Connection) -> Option<i64> {
    db.query_row("PRAGMA main.data_version", [], |r| r.get(0))
        .ok()
}

impl Fence {
    // Sample the observer *before* rechecking the writer handle. Our own
    // COMMIT moves only the observer. An external write through that sample
    // moves the writer too; a later one is caught by the next sample(). A
    // reader that samples during the COMMIT waits for it: between the two it
    // would take our own write for an external one.
    fn commit(
        &self,
        db: &Connection,
        version: Option<i64>,
        prior: Option<Arc<Epoch>>,
        root: &Arc<str>,
        effect: Effect,
    ) -> rusqlite::Result<()> {
        let mut state = self.observer.lock().unwrap();
        db.execute_batch("COMMIT")?;
        let (observer, last, epoch) = &mut *state;
        if prior.is_none() || !matches!(effect, Effect::Unchanged) {
            *last = data_version(observer);
            if last.is_none()
                || version.is_none()
                || data_version(db) != version
                || !prior.as_ref().is_some_and(|p| Arc::ptr_eq(p, epoch))
            {
                *epoch = Arc::default();
            } else {
                *epoch = Arc::new(epoch.successor(root, effect));
            }
        }
        // Not only the writer's clean-up: the daemon's own small jobs can come
        // more often than that waits (032-1245).
        if epoch.unread() {
            *epoch = Arc::new(epoch.rested());
        }
        Ok(())
    }

    pub fn register(scratch: &Scratch, store: &Database) -> io::Result<Option<Arc<Self>>> {
        if store.kind != StoreKind::Main {
            return Ok(None);
        }
        let db = store.writer(false)?;
        db.execute_batch("PRAGMA query_only=ON")
            .map_err(io::Error::other)?;
        let fence = Arc::new(Self {
            path: db.path().ok_or(io::ErrorKind::InvalidData)?.into(),
            observer: Mutex::new((db, None, Arc::default())),
        });
        let mut main = MAIN.lock().unwrap();
        main.retain(|_, f| f.strong_count() != 0);
        main.insert(scratch.clone_id().into(), Arc::downgrade(&fence));
        Ok(Some(fence))
    }

    fn sample(&self) -> Option<Arc<Epoch>> {
        let mut state = self.observer.lock().unwrap();
        let (db, last, epoch) = &mut *state;
        let version = data_version(db);
        if *last != version {
            *last = version;
            *epoch = Arc::default();
        }
        version.map(|_| epoch.clone())
    }

    fn invalidate(&self) {
        self.observer.lock().unwrap().2 = Arc::default();
    }

    fn warm(&self) -> bool {
        self.observer.lock().unwrap().2.warm()
    }
}

struct Bound {
    db: *const Connection,
    schema: i64,
    epoch: Arc<Epoch>,
}
thread_local! {
    static PIN: RefCell<Option<Bound>> = const { RefCell::new(None) };
}

// DDL does not increment total_changes. Do not trust a changed schema or
// a connection on which temp objects could shadow the validated Main tables,
// other than the two views of a connection that hides rows.
fn schema(tx: &Transaction<'_>) -> Option<i64> {
    let version = |sql| tx.query_row(sql, [], |r| r.get::<_, i64>(0)).ok();
    if ![0, squeal_store::withdrawn::VIEWS].contains(&version("PRAGMA temp.schema_version")?) {
        return None;
    }
    version("PRAGMA main.schema_version")
}

// Only snapshot() and a read-only pre-mutation guard may pin a validated
// connection. Other connections and the apply stage use the full SQL path.
pub(crate) fn epoch(tx: &Transaction<'_>) -> Option<Arc<Epoch>> {
    PIN.with_borrow(|slot| {
        let p = slot.as_ref()?;
        (std::ptr::eq(p.db, &**tx) && !tx.is_autocommit() && schema(tx) == Some(p.schema))
            .then(|| p.epoch.clone())
    })
}

fn scoped<T>(
    fence: Option<&Fence>,
    before: Option<Arc<Epoch>>,
    tx: &Transaction<'_>,
    f: impl FnOnce() -> T,
) -> T {
    let Some(epoch) = before.filter(|a| {
        fence
            .filter(|f| tx.path() == Some(f.path.as_str()))
            .and_then(Fence::sample)
            .is_some_and(|b| Arc::ptr_eq(a, &b))
    }) else {
        return f();
    };
    let Some(schema) = schema(tx) else { return f() };
    struct Reset(Option<Bound>);
    impl Drop for Reset {
        fn drop(&mut self) {
            PIN.replace(self.0.take());
        }
    }
    let _reset = Reset(PIN.replace(Some(Bound {
        db: &**tx,
        schema,
        epoch,
    })));
    f()
}

/// Pin the ordinary D5-validated read between two samples, not after it.
pub fn snapshot<T>(
    scratch: &Scratch,
    kind: StoreKind,
    read: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
) -> io::Result<T> {
    pinned(scratch, kind, None, read)
}

pub(crate) fn pinned<T>(
    scratch: &Scratch,
    kind: StoreKind,
    deadline: Option<Instant>,
    read: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
) -> io::Result<T> {
    let fence = if kind == StoreKind::Main {
        MAIN.lock()
            .unwrap()
            .get(scratch.clone_id())
            .and_then(Weak::upgrade)
    } else {
        None
    };
    let mut read = Some(read);
    let mut attempts = 0..3;
    loop {
        attempts.next();
        let before = fence.as_deref().and_then(Fence::sample);
        let run = |tx: &Transaction<'_>| {
            // A commit between the sample and the snapshot: neither epoch is
            // proven. Open another, that costs less than a whole read.
            if let (Some(a), Some(f)) = (&before, &fence)
                && !attempts.is_empty()
                && !f.sample().is_some_and(|b| Arc::ptr_eq(a, &b))
            {
                return Ok(None);
            }
            let read = read.take().unwrap();
            scoped(fence.as_deref(), before, tx, || read(tx)).map(Some)
        };
        let result = match deadline {
            Some(by) => super::database::snapshot_until(scratch, kind, by, run),
            None => super::database::snapshot(scratch, kind, run),
        };
        match result {
            Ok(None) => continue,
            Ok(Some(value)) => return Ok(value),
            Err(error) => {
                // The engine or a run moved on: that says nothing of the image.
                if let Some(f) = fence
                    && !crate::hook_read::published(&error)
                {
                    f.invalidate();
                }
                return Err(error);
            }
        }
    }
}

#[cfg(test)]
fn store() -> (tempfile::TempDir, Scratch, Database) {
    use std::{fs, os::unix::fs::PermissionsExt};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let store = Database::new(&scratch, StoreKind::Main).unwrap();
    (tmp, scratch, store)
}

#[test]
fn guard_failure_restores_the_same_connection_before_retirement() {
    use super::Priority;
    let (_tmp, scratch, store) = store();
    let mut worker = Worker {
        db: Some(store.jobs(true).unwrap()),
        fence: Fence::register(&scratch, &store).unwrap(),
        store,
        queue: &Queue::default(),
        rested: None,
    };
    for panic in [false, true] {
        let job = Job::guarded(
            "w",
            Priority::Edit,
            move |tx| {
                assert!(epoch(tx).is_some());
                if panic {
                    panic!("guard fault")
                }
                Err(rusqlite::Error::InvalidQuery)
            },
            |_| Ok(()),
        );
        // Bypass execute's normal discard-on-failure so a replacement
        // connection cannot conceal leaked state from either exit path.
        let Completion::RolledBack { error, .. } = worker.run(job) else {
            panic!("expected rollback")
        };
        assert_eq!(error.to_string().starts_with("writer job panicked"), panic);
        assert!(PIN.with_borrow(Option::is_none));
        let write = Job::new("w", Priority::Edit, |tx| {
            assert!(!tx.query_row("PRAGMA query_only", [], |row| row.get::<_, bool>(0))?);
            tx.execute("DELETE FROM main.test_file_keys", [])
        });
        assert!(matches!(worker.run(write), Completion::Committed(0)));
    }
}

#[cfg(test)]
mod publication;
