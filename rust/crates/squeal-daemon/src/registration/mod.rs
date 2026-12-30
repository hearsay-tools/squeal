//! One independently driven engine per root. See NOTES.md for ownership and retirement.
mod analysis;
pub(crate) mod coverage;
pub use analysis::Progress as AnalysisProgress;
pub use coverage::Stats as CoverageStats;
mod checkout;
mod drive;
pub mod evidence;
mod groups;
mod handle;
pub mod hosted;
pub(crate) mod notes;
pub mod projection;
mod remote;
mod root_lock;
mod shared;
mod slots;
pub(crate) use root_lock::mark_lock;
pub(crate) use root_lock::recovery_locks;
mod temp;
mod threads;
mod trace;
mod turns;

use crate::{
    journal::{self, Journal},
    scratch::{Scratch, Start},
    socket::Settings,
    writer::Writer,
};
#[cfg(feature = "daemon-allocator")]
pub(crate) use groups::GroupPin;
use handle::Mailbox;
pub(crate) use handle::SLOW;
pub use handle::{Exit, Handle, Observation, Snapshot};
#[cfg(feature = "daemon-allocator")]
pub(crate) use notes::note_settings;
use squeal_engine::assembly::Registration;
use squeal_scheduler::capacity::{Admission, Capacity};
use squeal_store::layout;
use squeal_worktree::WorktreeEnv;
use std::{
    collections::HashMap,
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::AtomicU64},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use temp::Temp;
pub use temp::cleanup_abandoned;
pub(crate) use temp::{LIMIT, clean_abandoned};

/// Construct once per clone. Clones share a clock, root exclusion and capacity.
#[derive(Clone)]
pub struct Owners(Arc<Pool>);
struct Pool {
    shared: shared::Reader,
    slots: slots::Local,
    prune: remote::Prune,
    scratch: Scratch,
    writer: Writer,
    code: Writer,
    coverage_generation: Arc<AtomicU64>,
    lint: Writer,
    capacity: Capacity,
    temp_parent: PathBuf,
    quiet_after: Duration,
    origin: Instant,
    // 032-410: the execution host this pool's `capacity` and `origin` came from.
    host: Option<hosted::Host>,
    #[cfg(test)]
    probe: faults::Probe,
    // Live owners carry their own admission. Quarantined roots retain it here.
    roots: Mutex<HashMap<String, Option<Admission>>>,
}
impl Owners {
    pub fn new(
        scratch: Scratch,
        main: Writer,
        capacity: Capacity,
        temp_parent: PathBuf,
        quiet_after: Duration,
    ) -> io::Result<Self> {
        Self::build(
            scratch,
            main,
            capacity,
            temp_parent,
            quiet_after,
            Instant::now(),
            None,
        )
    }

    fn build(
        scratch: Scratch,
        main: Writer,
        capacity: Capacity,
        temp_parent: PathBuf,
        quiet_after: Duration,
        origin: Instant,
        host: Option<hosted::Host>,
    ) -> io::Result<Self> {
        temp::validate(&temp_parent)?;
        Ok(Self(Arc::new(Pool {
            shared: Default::default(),
            slots: Default::default(),
            prune: Default::default(),
            coverage_generation: Arc::default(),
            scratch,
            code: main.code().ok_or(io::ErrorKind::BrokenPipe)?,
            lint: main.lint().ok_or(io::ErrorKind::BrokenPipe)?,
            writer: main,
            capacity,
            temp_parent,
            quiet_after,
            origin,
            host,
            #[cfg(test)]
            probe: Box::new(|_, _| {}),
            roots: Mutex::default(),
        })))
    }

    /// Asynchronous bootstrap. A handle is not proof of readiness or successful startup.
    pub fn start(&self, settings: Settings) -> io::Result<Handle> {
        let root = settings
            .root
            .to_str()
            .ok_or_else(|| io::Error::other("non-UTF8 registration root"))?;
        let id = layout::worktree_id_of_real_path(root);
        let pool = &self.0;
        if let Some(host) = &pool.host {
            host.open(&settings)?;
        }
        let admission = pool.capacity.register().ok_or(io::ErrorKind::WouldBlock)?;
        {
            let mut roots = pool.roots.lock().unwrap();
            if roots.contains_key(&id) {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            roots.insert(id.clone(), None);
        }
        let result = pool.spawn(&id, settings, admission);
        if result.is_err() {
            pool.release(&id);
        }
        result
    }

    /// Roots whose failed fence left their admission charged in this pool.
    /// Dropping the last `Owners` and owner thread releases them, so check
    /// this before that drop (NOTES, "Hosted registration").
    pub fn quarantined(&self) -> usize {
        let roots = self.0.roots.lock().unwrap();
        roots.values().filter(|seat| seat.is_some()).count()
    }
}

impl Pool {
    fn release(&self, id: &str) {
        self.roots.lock().unwrap().remove(id);
    }
    fn now(&self) -> u64 {
        self.origin.elapsed().as_millis() as u64
    }

    fn spawn(
        self: &Arc<Self>,
        id: &str,
        settings: Settings,
        admission: Admission,
    ) -> io::Result<Handle> {
        let temp = Arc::new(Temp::create(&self.temp_parent)?);
        let (handle, mail) = Handle::channel(&temp, &settings, self.origin)?;
        // The owner looks at both after each commit of any worktree.
        self.writer.attach(mail.bell());
        self.code.attach(mail.bell());
        let owner = Owner {
            pool: self.clone(),
            id: id.to_owned(),
            temp: temp.clone(),
            mail,
        };
        match thread::Builder::new()
            .name(format!("engine-{id}"))
            .spawn(move || owner.run(settings, admission))
        {
            Ok(join) => Ok(handle.attach(join)),
            Err(error) => {
                temp.cleanup()?;
                Err(error)
            }
        }
    }
}

impl Settings {
    /// Registration and hook evidence must agree on the exact session inputs.
    pub(crate) fn worktree_env(&self, temp: &Path) -> io::Result<WorktreeEnv> {
        WorktreeEnv::new(
            self.root.clone(),
            temp.into(),
            self.home.clone(),
            self.git.clone(),
            self.session_node().map(Path::to_owned),
            self.env.clone(),
        )
    }
}

/// A hook ends within 1.8 s, and its vote soon after.
const UNLOADED: Duration = Duration::from_secs(3);

struct Owner {
    pool: Arc<Pool>,
    id: String,
    temp: Arc<Temp>,
    mail: Mailbox,
}
impl Owner {
    fn start(&self, s: Settings, commit: bool) -> io::Result<Journal> {
        let env = s.worktree_env(&self.temp.path)?;
        #[cfg(test)]
        let real_git = s.git == Path::new("/usr/bin/git");
        let mut reg = Registration::new(env, s.bundle, self.temp.incarnation.clone());
        reg.commit_tree = commit;
        // A Mac of the CI can keep every new process waiting for 5 s. A test with a
        // git of its own can hold it, and counts on the limit of the product.
        #[cfg(test)]
        if real_git {
            reg.git_timeout = Duration::from_secs(20);
        }
        reg.coverage_provider = coverage::provider(&reg.cli);
        let bell = self.mail.bell().clone();
        reg.ring = Arc::new(move || bell.ring());
        reg.threads = Arc::new(threads::of_a_look(self.pool.capacity.clone()));
        Journal::start(
            &self.pool.scratch,
            &self.pool.writer,
            reg,
            self.pool.now(),
            epoch()?,
        )
    }

    /// No engine starts with settings that do not load. The hook that began this
    /// one names the reason, and its vote needs the engine: at an end before
    /// that, the next hook tells the same again. Settings that load meanwhile
    /// start it. A command that asks ends the wait: it reads the reason that the
    /// end puts on record.
    fn await_settings(&self, root: &Path) {
        let end = Instant::now() + UNLOADED;
        let broken = || {
            let loaded = squeal_policy::load_bounded_policy(root);
            loaded.is_ok_and(|p| p.needs_previous())
        };
        let over = || self.mail.stopped() || self.mail.asked() || Instant::now() >= end;
        while !over() && broken() {
            // As after the end: a hook that asks the engine now gets no answer.
            let call = self.mail.next(Duration::from_millis(50));
            if let Some(call) = call.filter(|call| call.command.commanded()) {
                return self.mail.again(call);
            }
        }
    }

    fn run(self, settings: Settings, admission: Admission) -> io::Result<Exit> {
        // Never drop admission on an unwind or failed fence. The tombstone and
        // one small capacity slot then last for the lifetime of this clone.
        let mut seat = Seat {
            owner: &self,
            admission: Some(admission),
        };
        // A hosted root refused or stopped before submission never ran, so it
        // must not clear a prior or foreign running claim on its id.
        let mut started = self.pool.host.is_none();
        // 032-436: a live root's 001 D10 singleton, held from before its
        // journal and remote leases until its teardown below ends. Without
        // it nothing ran: a running claim on this id is another owner's.
        let mut lock = None;
        let live = self.pool.scratch.is_live();
        let result = catch_unwind(AssertUnwindSafe(|| -> io::Result<bool> {
            let mut slots = None;
            if let Some(host) = &self.pool.host {
                // Before the journal, engine, lint or remote return plans.
                match host.admit(&self, &settings, seat.admission.as_ref().unwrap())? {
                    hosted::Admit::Queued(group_slots) => {
                        started = true;
                        slots = Some(group_slots);
                    }
                    hosted::Admit::Stopped => {
                        journal::fence(&self.pool.writer, &self.id)?;
                        return Ok(false);
                    }
                }
            }
            self.await_settings(&settings.root);
            let mut start = Start::new(&self.pool.scratch, Some(&self.id));
            if live {
                let common = self.pool.scratch.common_dir();
                let stopped = || self.mail.stopped();
                match root_lock::acquire(common, &self.id, root_lock::WINDOW, stopped) {
                    Ok(held) => lock = Some(held),
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                        journal::fence(&self.pool.writer, &self.id)?;
                        return Ok(false);
                    }
                    Err(e) => return Err(e),
                }
            }
            start.done("the lock of the worktree");
            let bundle = settings.bundle.clone();
            let commit = self.pool.scratch.is_live()
                && checkout::verified(self.pool.scratch.common_dir(), &settings.root);
            start.done("looking at the checkout");
            let mut j = self.start(settings, commit)?;
            if let Some(mut slots) = slots {
                j.engine_mut()
                    .group_slots(move |name, cap, files| slots.take(name, cap, files));
            }
            j.first_result = self.mail.trace.result.clone();
            j.mapper.pid = self.mail.trace.mapper.clone();
            j.coverage_generation = self.pool.coverage_generation.clone();
            self.configure(j.engine_mut(), seat.admission.as_ref().unwrap())?;
            let analysis = analysis::Analysis::start(
                &self,
                bundle,
                seat.admission.as_ref().unwrap().analysis(),
            )?;
            start.whole("the registration of the worktree, in all");
            let ended = self.drive(&mut j, seat.admission.as_mut().unwrap(), analysis, commit);
            self.mail.stop();
            let began = self.mail.stopped_at().unwrap_or_else(Instant::now);
            let mut stop = Start::stopping(&self.pool.scratch, Some(&self.id), began);
            stop.done("saving what its runs had found");
            j.retire_in_parts(|part| stop.done(part))?;
            ended.map(|()| false)
        }));
        self.mail.stop();
        let failed = match result {
            Ok(Ok(failed)) => failed,
            // No producer, no retry and no engine remain, even on failed start.
            ended => {
                // A test hears `Unavailable` or a broken pipe, without the reason.
                #[cfg(any(test, feature = "dev-harness"))]
                eprintln!("the engine ended: {ended:?}");
                // Not for a root that another owner holds.
                if let Ok(Err(e)) = &ended
                    && (lock.is_some() || !live)
                {
                    let _ = drive::record_ended(&self, e);
                }
                // The daemon ends too if this was its last worktree.
                if let Some(why) = crate::panics::of_engine(&ended) {
                    let line = format!("the engine of this worktree ended: {why}");
                    self.pool.scratch.log(&self.id, &line);
                }
                journal::fence(&self.pool.writer, &self.id)?;
                true
            }
        };
        if started && live && lock.is_some() {
            drive::claims::clear(&self.pool, &self.id)?;
        }
        // The journal fenced Main, including the unwind path. Sidecars and
        // analysis jobs share the same root FIFO, even for abandoned tickets.
        let mut stop = Start::stopping(&self.pool.scratch, Some(&self.id), Instant::now());
        journal::fence(&self.pool.code, &self.id)?;
        journal::fence(&self.pool.lint, &self.id)?;
        // Remote cleanup and every fence are done: release before the exit
        // is reported, so a stop that saw this retirement finds it free.
        drop(lock.take());
        stop.done("waiting for its last writes to code.sqlite and lint.sqlite");
        let cleanup_failed = self.temp.cleanup().is_err();
        stop.done("removing its folder for temporary files");
        drop(seat.admission.take());
        self.pool.release(&self.id);
        Ok(Exit {
            failed,
            cleanup_failed,
        })
    }
}

// No lock spans a step, filesystem call or fence. Early return or unwind
// moves the still-charged seat into the pool rather than releasing it.
struct Seat<'a> {
    owner: &'a Owner,
    admission: Option<Admission>,
}
impl Drop for Seat<'_> {
    fn drop(&mut self) {
        if let Some(admission) = self.admission.take() {
            let mut roots = self.owner.pool.roots.lock().unwrap();
            roots.insert(self.owner.id.clone(), Some(admission));
        }
    }
}
fn epoch() -> io::Result<i64> {
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?;
    i64::try_from(at.as_millis()).map_err(io::Error::other)
}

#[cfg(test)]
thread_local! {
    pub(crate) static AFTER_FRESH_SENT: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    pub(crate) static BEFORE_CONFIRM: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    pub(crate) static BEFORE_GROUPS: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    pub(crate) static AFTER_GROUPS_SENT: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
#[path = "../../tests/registration/faults.rs"]
mod faults;

#[cfg(all(test, feature="dev-harness"))]
pub(crate) fn review_runner_notes(repo:&crate::review_engine::journal::Repo,id:&str,step:usize) {
 use std::os::unix::fs::PermissionsExt;
 let tmp=tempfile::tempdir().unwrap();let path=tmp.path().canonicalize().unwrap();
 std::fs::set_permissions(&path,std::fs::Permissions::from_mode(0o700)).unwrap();
 let owners=Owners::new(repo.scratch.clone(),repo.writer.clone(),squeal_scheduler::capacity::Capacity::new(1.try_into().unwrap(),2.try_into().unwrap()),path,std::time::Duration::from_secs(30)).unwrap();
 let temp=Arc::new(Temp::create(&owners.0.temp_parent).unwrap());
 let (_,mail)=Handle::channel(&temp,&crate::review_engine::settings(&repo.root),Instant::now()).unwrap();
 let owner=Owner{pool:owners.0.clone(),id:id.to_owned(),temp:temp.clone(),mail};
 drive::review_batch(&owner,step);drop(owner);temp.cleanup().unwrap();
}
