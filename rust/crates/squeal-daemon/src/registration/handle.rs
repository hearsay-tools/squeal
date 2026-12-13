use super::*;
use projection::Projected;
use squeal_engine::assembly::{Control, Status};
use squeal_scheduler::Ask;
use squeal_store::repos::TestFileRef;
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
};

/// Last observed control data. Readiness is not a verdict or a freshness claim.
#[derive(Clone, Copy, Debug)]
pub struct Observation {
    pub at_ms: u64,
    pub revision: i64,
    pub ready: bool,
    pub quiet: bool,
    pub running: bool,
    pub executing: bool,
    pub pending: bool,
    pub conflict: bool,
    pub hold_until: Option<u64>,
    pub files: usize,
    pub hosts: usize,
    pub events: u64,
    pub problem: bool,
    pub last_loss: bool,
    pub idle_due: bool,
    pub unsatisfiable: Option<Ask>,
    pub notifications: u64,
    /// Last committed (transition id, revision), under this handle's incarnation only.
    pub latest: Option<(i64, i64)>,
}
#[derive(Default)]
pub(super) struct Counters {
    pub unsatisfiable: Option<Ask>,
    pub notifications: u64,
    pub latest: Option<(i64, i64)>,
}
impl Counters {
    pub fn observe(&self, c: Control<'_>, at_ms: u64) -> Observation {
        Observation {
            at_ms,
            revision: c.revision,
            ready: c.ready,
            quiet: c.quiet,
            running: c.running,
            executing: c.executing,
            pending: c.pending,
            conflict: c.conflict,
            hold_until: c.hold_until,
            files: c.files,
            hosts: c.hosts,
            events: c.events,
            problem: c.problem.is_some(),
            last_loss: c.last_loss.is_some(),
            idle_due: c.idle_due,
            unsatisfiable: self.unsatisfiable,
            notifications: self.notifications,
            latest: self.latest,
        }
    }
}

#[derive(Debug)]
pub struct Snapshot<T = Status> {
    pub observation: Observation,
    pub detail: Option<T>,
}
/// Always fenced. Failure and leftover scratch are separate from that proof.
#[derive(Clone, Copy, Debug)]
pub struct Exit {
    pub failed: bool,
    pub cleanup_failed: bool,
}

pub(super) enum Response {
    Full(Snapshot),
    Queued(usize),
    Evidence(io::Result<evidence::Evidence>),
    Projected(Projected),
}

pub(super) enum Command {
    Status,
    Inspect,
    Groups(groups::Groups),
    Nudge,
    Evidence,
    Fresh,
    Confirm { pin_idle: bool },
    Refresh(bool),
    Run(Vec<TestFileRef>, u32),
}
pub(super) struct Call {
    pub command: Command,
    pub deadline: Instant,
    pub project: bool,
    pub reply: SyncSender<io::Result<Response>>,
}
#[derive(Default)]
struct Shared {
    stopped: AtomicBool,
    last: Mutex<Option<Observation>>,
}
pub(super) struct Mailbox {
    shared: Arc<Shared>,
    pub rx: Receiver<Call>,
}
impl Mailbox {
    pub fn stopped(&self) -> bool {
        self.shared.stopped.load(Ordering::Acquire)
    }
    pub fn stop(&self) {
        self.shared.stopped.store(true, Ordering::Release);
    }
    pub fn publish(&self, o: Observation) {
        *self.shared.last.lock().unwrap() = Some(o);
    }
}

enum Thread {
    Running(thread::JoinHandle<io::Result<Exit>>),
    Done(Result<Exit, io::ErrorKind>),
}
struct Endpoint {
    settings: Settings,
    incarnation: String,
    temp: PathBuf,
    shared: Arc<Shared>,
    tx: SyncSender<Call>,
    thread: Mutex<Thread>,
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Release);
    }
}
/// Never redirected to another registration. Keep one until retire returns Ok.
#[derive(Clone)]
pub struct Handle(Arc<Endpoint>);
impl Handle {
    pub(super) fn channel(temp: &Temp, settings: &Settings) -> (Self, Mailbox) {
        let (tx, rx) = mpsc::sync_channel(16);
        let shared = Arc::new(Shared::default());
        let handle = Self(Arc::new(Endpoint {
            settings: settings.clone(),
            incarnation: temp.incarnation.clone(),
            temp: temp.path.clone(),
            shared: shared.clone(),
            tx,
            thread: Mutex::new(Thread::Done(Err(io::ErrorKind::NotConnected))),
        }));
        (handle, Mailbox { shared, rx })
    }
    pub(super) fn attach(self, join: thread::JoinHandle<io::Result<Exit>>) -> Self {
        *self.0.thread.lock().unwrap() = Thread::Running(join);
        self
    }
    /// Compare the actual registration, including the literal root and session environment.
    pub(crate) fn matches(&self, settings: &Settings) -> bool {
        !self.0.shared.stopped.load(Ordering::Acquire) && self.0.settings == *settings
    }
    pub fn incarnation(&self) -> &str {
        &self.0.incarnation
    }
    pub fn temp(&self) -> &Path {
        &self.0.temp
    }
    pub(crate) fn live(&self) -> io::Result<()> {
        if self.0.shared.stopped.load(Ordering::Acquire) {
            Err(io::ErrorKind::BrokenPipe.into())
        } else {
            Ok(())
        }
    }
    pub fn last(&self) -> io::Result<Observation> {
        let last = *self.0.shared.last.lock().unwrap();
        self.live()?;
        last.ok_or_else(|| io::ErrorKind::WouldBlock.into())
    }
    /// Full internal history. Service requests must use the projected methods instead.
    pub fn status(&self, files: bool, deadline: Instant) -> io::Result<Snapshot> {
        if files {
            self.call(Command::Status, deadline)
        } else {
            self.compact(deadline)
        }
    }
    pub fn refresh(&self, files: bool, deadline: Instant) -> io::Result<Snapshot> {
        self.call(Command::Refresh(files), deadline)
    }
    fn compact<T>(&self, deadline: Instant) -> io::Result<Snapshot<T>> {
        remaining(deadline)?;
        Ok(Snapshot {
            observation: self.last()?,
            detail: None,
        })
    }
    pub fn projected_status(&self, files: bool, deadline: Instant) -> io::Result<Projected> {
        if files {
            self.project(Command::Status, deadline)
        } else {
            self.compact(deadline)
        }
    }
    pub fn projected_refresh(&self, files: bool, deadline: Instant) -> io::Result<Projected> {
        self.project(Command::Refresh(files), deadline)
    }
    pub fn request(
        &self,
        files: Vec<TestFileRef>,
        promote_ms: u32,
        deadline: Instant,
    ) -> io::Result<()> {
        if !crate::socket::selection::valid(&files, promote_ms) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.call(Command::Run(files, promote_ms), deadline)
            .map(drop)
    }
    fn call(&self, command: Command, deadline: Instant) -> io::Result<Snapshot> {
        let Response::Full(snapshot) = self.send(command, deadline, false)? else {
            unreachable!()
        };
        Ok(snapshot)
    }
    fn project(&self, command: Command, deadline: Instant) -> io::Result<Projected> {
        let Response::Projected(snapshot) = self.send(command, deadline, true)? else {
            unreachable!()
        };
        Ok(snapshot)
    }
    pub(super) fn send(
        &self,
        command: Command,
        deadline: Instant,
        project: bool,
    ) -> io::Result<Response> {
        self.live()?;
        let deadline = deadline.min(Instant::now() + Duration::from_secs(120));
        remaining(deadline)?;
        let (reply, rx) = mpsc::sync_channel(1);
        #[cfg(test)]
        let fresh = matches!(command, Command::Fresh);
        #[cfg(test)]
        let groups = matches!(command, Command::Groups(_));
        #[cfg(test)]
        if groups && let Some(before) = BEFORE_GROUPS.take() {
            before();
        }
        self.0
            .tx
            .try_send(Call {
                project,
                command,
                deadline,
                reply,
            })
            .map_err(|e| match e {
                TrySendError::Full(_) => io::ErrorKind::WouldBlock,
                TrySendError::Disconnected(_) => io::ErrorKind::BrokenPipe,
            })?;
        #[cfg(test)]
        if groups && let Some(after) = AFTER_GROUPS_SENT.take() {
            after();
        }
        #[cfg(test)]
        if fresh && let Some(after) = AFTER_FRESH_SENT.take() {
            after();
        }
        loop {
            self.live()?;
            match rx.recv_timeout(remaining(deadline)?.min(Duration::from_millis(25))) {
                Ok(result) => {
                    self.live()?;
                    remaining(deadline)?;
                    return result;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
            }
        }
    }
    pub fn stop(&self) {
        self.0.shared.stopped.store(true, Ordering::Release);
    }
    pub fn finished(&self) -> bool {
        match &*self.0.thread.lock().unwrap() {
            Thread::Running(t) => t.is_finished(),
            Thread::Done(_) => true,
        }
    }
    /// Timeout does not cancel retirement or authorize replacement. Safe to repeat.
    pub fn retire(&self, deadline: Instant) -> io::Result<Exit> {
        self.stop();
        let deadline = deadline.min(Instant::now() + Duration::from_secs(120));
        while !self.finished() {
            thread::sleep(remaining(deadline)?.min(Duration::from_millis(2)));
        }
        let mut state = self.0.thread.lock().unwrap();
        if let Thread::Done(exit) = &*state {
            return exit.map_err(Into::into);
        }
        let Thread::Running(join) =
            std::mem::replace(&mut *state, Thread::Done(Err(io::ErrorKind::Other)))
        else {
            unreachable!()
        };
        let result = join
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("registration thread failed")));
        *state = Thread::Done(result.as_ref().copied().map_err(io::Error::kind));
        result
    }
}
fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or_else(|| io::ErrorKind::TimedOut.into())
}
