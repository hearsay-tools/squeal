//! One active pass and one replaceable snapshot. A generation belongs to exactly
//! one registration, settled policy, ledger revision and set of input keys.
use super::*;
use crate::{
    bell::Bell,
    journal::queue::{Request, Step},
    writer::{Job, Priority, Writer},
};
use squeal_lint::store::LintNeeds;
use std::{
    sync::{
        Condvar,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Instant,
};

#[derive(Default)]
struct Slot {
    next: Option<Arc<Input>>,
    stopped: bool,
    status: Progress,
    finished: u64,
    ended: Option<Instant>,
    took: Duration,
    quiet: bool,
    /// It became quiet and the worker does not know yet.
    rest: bool,
}
/// What moved since the passes began that can still store something.
#[derive(Default)]
struct Moved {
    /// The last generation that came of anything else than known writes.
    other: u64,
    /// The files that were written, each with the last generation that has it.
    writes: HashMap<String, u64>,
}
#[derive(Default)]
struct Shared {
    slot: Mutex<Slot>,
    /// It only grows, under the lock of `moved`.
    generation: AtomicU64,
    moved: Mutex<Moved>,
    wake: Condvar,
    busy: AtomicBool,
    /// Set just before the worker's thread is over, also by a panic.
    over: AtomicBool,
}
impl Shared {
    /// Whether the pass of generation `active` may store what depends on `needs`.
    /// Without them only while it is the current one.
    fn stands(&self, active: u64, needs: Option<&LintNeeds>) -> bool {
        let moved = self.moved.lock().unwrap();
        self.generation.load(Ordering::Acquire) == active
            || needs.is_some_and(|n| {
                let mut writes = moved.writes.iter();
                moved.other <= active && !writes.any(|(p, &at)| at > active && n.reach(p))
            })
    }
}
/// The owner may sleep when the worker ends.
struct Over(Arc<Shared>, Arc<Bell>);
impl Drop for Over {
    fn drop(&mut self) {
        self.0.over.store(true, Ordering::Release);
        self.1.ring();
    }
}
pub(super) struct Lane {
    shared: Arc<Shared>,
    permits: Option<Arc<Permits>>,
    join: Option<thread::JoinHandle<()>>,
}

pub(super) trait Consumer {
    fn run(&mut self, db: &Arc<Backend>, input: &Input) -> io::Result<Progress>;
    /// The worktree went quiet: keep only what the next pass cannot read again.
    fn rest(&mut self) {}
}

impl Lane {
    pub fn start(
        owner: &Owner,
        kind: StoreKind,
        writer: Writer,
        analysis: Option<squeal_scheduler::capacity::Analysis>,
        make: impl FnOnce() -> Box<dyn Consumer> + Send + 'static,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let permits = analysis.map(|a| Arc::new(Permits::new(a, owner.pool.origin)));
        let db = Backend {
            pids: owner.mail.trace.lint.clone(),
            kind,
            scratch: owner.pool.scratch.clone(),
            permits: permits.clone(),
            id: owner.id.clone(),
            writer,
            shared: shared.clone(),
            active: AtomicU64::default(),
            broken: Default::default(),
            bell: owner.mail.bell().clone(),
        };
        let over = Over(shared.clone(), db.bell.clone());
        let join = thread::Builder::new()
            .name(format!("{}-{}", kind.file_name(), owner.id))
            .spawn(move || {
                let _over = over;
                Arc::new(db).drive(make());
            })?;
        Ok(Self {
            shared,
            permits,
            join: Some(join),
        })
    }
    /// Publishes the next generation. With permits, under their ask lock:
    /// no older pass asks the host after this, and its demand ends.
    fn supersede(&self) {
        let bump = || {
            let _moved = self.shared.moved.lock().unwrap();
            self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1
        };
        match &self.permits {
            Some(p) => p.invalidate(bump),
            None => {
                bump();
            }
        }
    }
    pub fn replace(&self, next: Option<Arc<Input>>) {
        self.moved(None);
        self.follow(next);
    }
    /// The files that were written, before the generation that has them. None:
    /// something else happened, or nobody knows. Then no older pass stores more.
    pub fn moved(&self, writes: Option<Vec<&str>>) {
        let mut moved = self.shared.moved.lock().unwrap();
        let next = self.shared.generation.load(Ordering::Acquire) + 1;
        let Some(writes) = writes else {
            moved.other = next;
            return;
        };
        for path in writes {
            moved.writes.insert(path.to_owned(), next);
        }
    }
    /// As `replace`, when `moved` was told of all that happened.
    pub fn follow(&self, next: Option<Arc<Input>>) {
        let mut slot = self.shared.slot.lock().unwrap();
        self.supersede();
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
    /// A quiet lane still runs the passes it is given. It rests after each.
    pub fn quiet(&self, quiet: bool) {
        let mut slot = self.shared.slot.lock().unwrap();
        if slot.quiet != quiet {
            slot.quiet = quiet;
            slot.rest = quiet;
            self.shared.wake.notify_one();
        }
    }
    pub fn nudge(&self) {
        let mut slot = self.shared.slot.lock().unwrap();
        if slot.status.wake_at.is_some() {
            slot.status.wake_at = Some(0);
            self.shared.wake.notify_one();
        }
    }
    pub fn finished(&self) -> u64 {
        self.shared.slot.lock().unwrap().finished
    }
    pub fn past(&self) -> pace::Past {
        let slot = self.shared.slot.lock().unwrap();
        pace::Past {
            answered: slot.status.revision.is_some() || slot.status.problem,
            ended: slot.ended,
            took: slot.took,
        }
    }
    pub fn status(&self) -> io::Result<Progress> {
        let ended = self.join.as_ref().unwrap().is_finished();
        if ended || self.shared.over.load(Ordering::Acquire) {
            return Err(io::Error::other("analysis worker exited"));
        }
        Ok(self.shared.slot.lock().unwrap().status)
    }
    pub fn stop(&self) {
        self.moved(None);
        let mut slot = self.shared.slot.lock().unwrap();
        self.supersede();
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

#[cfg(test)]
thread_local! {
    /// How far back the lane's next clock reads are set; the last one stays.
    pub(super) static BACK: std::cell::RefCell<Vec<i64>> = const { std::cell::RefCell::new(vec![]) };
}
fn now() -> io::Result<i64> {
    let at = epoch()?;
    #[cfg(test)]
    let at = BACK.with_borrow_mut(|b| match b.len() {
        0 => at,
        1 => at - b[0],
        _ => at - b.remove(0),
    });
    Ok(at)
}

pub(super) struct Backend {
    pub pids: [squeal_lint::provider::LivePid; 2],
    pub kind: StoreKind,
    pub scratch: Scratch,
    /// Lint only: the code lane takes no analysis permits.
    pub permits: Option<Arc<Permits>>,
    pub id: String,
    writer: Writer,
    shared: Arc<Shared>,
    active: AtomicU64,
    broken: AtomicBool,
    /// The owner publishes the state of a pass when it ends (032-591).
    bell: Arc<Bell>,
}
impl Backend {
    fn drive(self: Arc<Self>, worker: Box<dyn Consumer>) {
        let permits = self.permits.clone();
        self.passes(worker);
        // Stopped or fenced: no lint demand outlives the lane.
        if let Some(p) = permits {
            p.cancel();
        }
    }
    fn passes(self: Arc<Self>, mut worker: Box<dyn Consumer>) {
        let mut current = None;
        loop {
            let mut slot = self.shared.slot.lock().unwrap();
            loop {
                if slot.stopped {
                    return;
                }
                if std::mem::take(&mut slot.rest) {
                    worker.rest();
                }
                if let Some(next) = slot.next.take() {
                    current = Some(next);
                    let active = self.shared.generation.load(Ordering::Acquire);
                    self.active.store(active, Ordering::Release);
                    let mut moved = self.shared.moved.lock().unwrap();
                    moved.writes.retain(|_, at| *at > active);
                    break;
                }
                let generation = self.generation();
                let renewing = current.is_some()
                    && !self.stale()
                    && (self.permits.as_ref()).is_some_and(|p| p.renewing(generation));
                let due = slot.status.wake_at.map(|at| {
                    let ms = at.saturating_sub(now().unwrap_or(at));
                    Duration::from_millis(ms.max(0) as u64)
                });
                if due == Some(Duration::ZERO) {
                    slot.status.pending = true;
                    break;
                }
                // Renewal never delays a due wake, an input or a stop.
                let timeout = match renewing {
                    true => Some(due.map_or(permits::RENEW, |d| d.min(permits::RENEW))),
                    false => due,
                };
                let timed_out;
                (slot, timed_out) = match timeout {
                    Some(t) => {
                        let (slot, wait) = self.shared.wake.wait_timeout(slot, t).unwrap();
                        (slot, wait.timed_out())
                    }
                    None => (self.shared.wake.wait(slot).unwrap(), false),
                };
                // It waited this long, also when the clock was set back.
                if timed_out && timeout == due {
                    slot.status.wake_at = slot.status.wake_at.map(|_| 0);
                }
                if renewing
                    && !slot.stopped
                    && slot.next.is_none()
                    && !self.stale()
                    && self.permits.as_ref().unwrap().renew(generation) == permits::Renewal::Run
                {
                    slot.status.pending = true;
                    break;
                }
            }
            drop(slot);
            let input = current.as_ref().unwrap();
            let generation = self.generation();
            if let Some(p) = &self.permits {
                p.begin();
            }
            let began = Instant::now();
            let result = worker.run(&self, input);
            if let Some(p) = &self.permits {
                p.end(generation);
            }
            if self.broken.load(Ordering::Acquire) {
                return;
            }
            let mut slot = self.shared.slot.lock().unwrap();
            (slot.ended, slot.took) = (Some(Instant::now()), began.elapsed());
            if slot.quiet {
                slot.rest = false;
                worker.rest();
            }
            if !self.stale() {
                slot.finished = slot.finished.wrapping_add(1);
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
            drop(slot);
            self.bell.ring();
        }
    }
    pub fn busy(&self) -> bool {
        self.shared.busy.load(Ordering::Acquire)
    }
    /// The generation of the pass this lane runs or last ran.
    pub fn generation(&self) -> u64 {
        self.active.load(Ordering::Acquire)
    }
    pub fn stale(&self) -> bool {
        self.shared.generation.load(Ordering::Acquire) != self.active.load(Ordering::Acquire)
    }
    /// The files that were written since the pass began, as far as it is known.
    pub fn written(&self) -> HashSet<String> {
        let active = self.active.load(Ordering::Acquire);
        let moved = self.shared.moved.lock().unwrap();
        let since = moved.writes.iter().filter(|(_, at)| **at > active);
        since.map(|(path, _)| path.clone()).collect()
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
        self.write_with(None, apply)
    }
    /// A superseded pass still stores what depends on nothing that moved.
    pub fn write_with(
        &self,
        needs: Option<Arc<LintNeeds>>,
        apply: impl Fn(&rusqlite::Transaction<'_>) -> rusqlite::Result<()> + Send + 'static,
    ) -> io::Result<()> {
        let active = self.active.load(Ordering::Acquire);
        if !self.shared.stands(active, needs.as_deref()) || self.broken.load(Ordering::Acquire) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let shared = self.shared.clone();
        let priority = if self.kind == StoreKind::Lint {
            Priority::Edit
        } else {
            Priority::Reconcile
        };
        // An accepted ticket can wait behind a different root. Check inside
        // the writer, not only when submitting. No lock or external work here.
        let job = Job::conditional(self.id.clone(), priority, move |tx| {
            if !shared.stands(active, needs.as_deref()) {
                return Ok(None);
            }
            apply(tx)?;
            Ok(shared.stands(active, needs.as_deref()).then_some(()))
        });
        self.outcome(Request::new(job).wait(&self.writer))
    }
    /// Also when the pass is superseded: only for rows that are true of every
    /// worktree and every revision. It waits for the one before, not for this
    /// one: `settle` does.
    pub fn keep(
        &self,
        open: &mut Option<Request<()>>,
        apply: impl Fn(&rusqlite::Transaction<'_>) -> rusqlite::Result<()> + Send + 'static,
    ) -> io::Result<()> {
        self.settle(open)?;
        if self.broken.load(Ordering::Acquire) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let job = Job::new(self.id.clone(), Priority::Reconcile, apply);
        let begun = Request::new(job).poll(&self.writer);
        self.outcome(begun.map(|step| {
            if let Step::Pending(request) = step {
                *open = Some(request);
            }
        }))
    }
    pub fn settle(&self, open: &mut Option<Request<()>>) -> io::Result<()> {
        match open.take() {
            Some(request) => self.outcome(request.wait(&self.writer)),
            None => Ok(()),
        }
    }
    fn outcome(&self, result: io::Result<()>) -> io::Result<()> {
        match result {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => Err(e),
            Err(e) => {
                // Includes ambiguous completion. Retire and fence, never replay.
                self.broken.store(true, Ordering::Release);
                eprintln!("{} {}: {e}", self.kind.file_name(), self.id);
                Err(e)
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/registration/lane.rs"]
mod tests;
