//! One active pass and one replaceable snapshot. A generation belongs to exactly
//! one registration, settled policy, ledger revision and set of input keys.
use super::*;
use crate::{
    journal::queue::Request,
    writer::{Job, Priority, Writer},
};
use std::sync::{
    Condvar,
    atomic::{AtomicU64, Ordering},
};

#[derive(Default)]
struct Slot {
    next: Option<Arc<Input>>,
    stopped: bool,
    status: Progress,
}
#[derive(Default)]
struct Shared {
    slot: Mutex<Slot>,
    generation: AtomicU64,
    wake: Condvar,
    busy: std::sync::atomic::AtomicBool,
}
pub(super) struct Lane {
    shared: Arc<Shared>,
    join: Option<thread::JoinHandle<()>>,
}

pub(super) trait Consumer {
    fn run(&mut self, db: &Arc<Backend>, input: &Input) -> io::Result<Progress>;
}

impl Lane {
    pub fn start(
        owner: &Owner,
        kind: StoreKind,
        writer: Writer,
        make: impl FnOnce() -> Box<dyn Consumer> + Send + 'static,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let db = Backend {
            pids: owner.mail.trace.lint.clone(),
            kind,
            scratch: owner.pool.scratch.clone(),
            capacity: owner.pool.capacity.clone(),
            origin: owner.pool.origin,
            id: owner.id.clone(),
            writer,
            shared: shared.clone(),
            active: AtomicU64::default(),
            broken: Default::default(),
        };
        let join = thread::Builder::new()
            .name(format!("{}-{}", kind.file_name(), owner.id))
            .spawn(move || Arc::new(db).drive(make()))?;
        Ok(Self {
            shared,
            join: Some(join),
        })
    }
    pub fn replace(&self, next: Option<Arc<Input>>) {
        let mut slot = self.shared.slot.lock().unwrap();
        self.shared.generation.fetch_add(1, Ordering::AcqRel);
        slot.next = next;
        slot.status = Progress {
            pending: true,
            ..Default::default()
        };
        self.shared.wake.notify_one();
    }
    pub fn busy(&self, busy: bool) {
        self.shared.busy.store(busy, Ordering::Release);
    }
    pub fn nudge(&self) {
        let mut slot = self.shared.slot.lock().unwrap();
        if slot.status.wake_at.is_some() {
            slot.status.wake_at = Some(0);
            self.shared.wake.notify_one();
        }
    }
    pub fn status(&self) -> io::Result<Progress> {
        if self.join.as_ref().unwrap().is_finished() {
            return Err(io::Error::other("analysis worker exited"));
        }
        Ok(self.shared.slot.lock().unwrap().status)
    }
    pub fn stop(&self) {
        let mut slot = self.shared.slot.lock().unwrap();
        self.shared.generation.fetch_add(1, Ordering::AcqRel);
        slot.stopped = true;
        self.shared.wake.notify_one();
    }
}
impl Drop for Lane {
    fn drop(&mut self) {
        self.stop();
        if self.join.take().unwrap().join().is_err() {
            eprintln!("analysis worker panicked during retirement");
        }
    }
}

pub(super) struct Backend {
    pub pids: [squeal_lint::provider::LivePid; 2],
    pub kind: StoreKind,
    pub scratch: Scratch,
    pub capacity: squeal_scheduler::capacity::Capacity,
    pub origin: std::time::Instant,
    pub id: String,
    writer: Writer,
    shared: Arc<Shared>,
    active: AtomicU64,
    broken: std::sync::atomic::AtomicBool,
}
impl Backend {
    fn drive(self: Arc<Self>, mut worker: Box<dyn Consumer>) {
        let mut current = None;
        loop {
            let mut slot = self.shared.slot.lock().unwrap();
            loop {
                if slot.stopped {
                    return;
                }
                if let Some(next) = slot.next.take() {
                    current = Some(next);
                    self.active.store(
                        self.shared.generation.load(Ordering::Acquire),
                        Ordering::Release,
                    );
                    break;
                }
                slot = if let Some(at) = slot.status.wake_at {
                    let ms = at.saturating_sub(epoch().unwrap_or(at));
                    if ms <= 0 {
                        slot.status.pending = true;
                        break;
                    }
                    self.shared
                        .wake
                        .wait_timeout(slot, Duration::from_millis(ms as u64))
                        .unwrap()
                        .0
                } else {
                    self.shared.wake.wait(slot).unwrap()
                };
            }
            drop(slot);
            let input = current.as_ref().unwrap();
            let result = worker.run(&self, input);
            if self.broken.load(Ordering::Acquire) {
                return;
            }
            let mut slot = self.shared.slot.lock().unwrap();
            if !self.stale() {
                slot.status = match result {
                    Ok(mut progress) => {
                        progress.revision = Some(input.revision);
                        progress
                    }
                    Err(e) => {
                        eprintln!(
                            "{} {} revision {}: {e}",
                            self.kind.file_name(),
                            self.id,
                            input.revision
                        );
                        Progress {
                            problem: true,
                            ..Default::default()
                        }
                    }
                };
            }
        }
    }
    pub fn busy(&self) -> bool {
        self.shared.busy.load(Ordering::Acquire)
    }
    pub fn stale(&self) -> bool {
        self.shared.generation.load(Ordering::Acquire) != self.active.load(Ordering::Acquire)
    }
    pub fn read<T>(
        &self,
        f: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<T>,
    ) -> io::Result<T> {
        writer::snapshot(&self.scratch, self.kind, f)
    }
    pub fn write(
        &self,
        apply: impl Fn(&rusqlite::Transaction<'_>) -> rusqlite::Result<()> + Send + 'static,
    ) -> io::Result<()> {
        if self.stale() || self.broken.load(Ordering::Acquire) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let shared = self.shared.clone();
        let active = self.active.load(Ordering::Acquire);
        let priority = if self.kind == StoreKind::Lint {
            Priority::Edit
        } else {
            Priority::Reconcile
        };
        // An accepted ticket can wait behind a different root. Check inside
        // the writer, not only when submitting. No lock or external work here.
        let job = Job::new(self.id.clone(), priority, move |tx| {
            if shared.generation.load(Ordering::Acquire) != active {
                return Ok(false);
            }
            apply(tx)?;
            if shared.generation.load(Ordering::Acquire) != active {
                // Force the outer writer to roll back, including every SQL row
                // in this part. Only a proven rollback preserves this marker.
                return Err(rusqlite::Error::ToSqlConversionFailure(Box::new(
                    io::Error::from(io::ErrorKind::Interrupted),
                )));
            }
            Ok(true)
        });
        match Request::new(job).wait(&self.writer) {
            Ok(true) => Ok(()),
            Ok(false) => Err(io::ErrorKind::Interrupted.into()),
            Err(e)
                if matches!(e.get_ref().and_then(|e| e.downcast_ref::<rusqlite::Error>()),
                    Some(rusqlite::Error::ToSqlConversionFailure(cause))
                    if cause.downcast_ref::<io::Error>().is_some_and(|e| e.kind()==io::ErrorKind::Interrupted)
                ) =>
            {
                Err(io::ErrorKind::Interrupted.into())
            }
            Err(e) => {
                // Includes ambiguous completion. Retire and fence, never replay.
                self.broken.store(true, Ordering::Release);
                eprintln!("{} {}: {e}", self.kind.file_name(), self.id);
                Err(e)
            }
        }
    }
}
