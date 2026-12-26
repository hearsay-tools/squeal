//! Clone-wide authority for hook lifecycle operations, independent of engine readiness.
mod again;
mod beside;
mod client;
mod departure;
mod open;
mod prior;
mod sides;

#[cfg(test)]
pub(crate) use again::WatchAgain;
#[cfg(test)]
pub(crate) use beside::Watch;
pub(crate) use client::checked;
#[cfg(feature = "daemon-allocator")]
pub(crate) use client::open_inactive;
pub use client::{call, open_offline_checked, open_seeded};
pub use open::{Open, Registered, Seed};
pub use prior::{OpenPrior, OpenTarget};
pub(crate) use sides::lines_key;
pub use sides::{Lines, Sides, forget_lines, lines};

use crate::{
    consumers::{Key, Pin},
    scratch::Scratch,
    socket::Refusal,
    writer::{self, Completion, Job, Rejected, Writer, Writers},
};
use rusqlite::Transaction;
use squeal_hooks::{Hook, Lifecycle};
use squeal_store::{StoreKind, layout::worktree_id_of_real_path};
#[cfg(feature = "daemon-allocator")]
use std::sync::{Condvar, Mutex};
use std::{
    io,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// Delete a generation's saved main header in the transaction that removes it.
pub type Forget = fn(&Transaction<'_>, &Pin) -> rusqlite::Result<()>;

/// Construct once per clone lifetime. Only the guard owner supplies writer handles.
pub struct Owner {
    scratch: Scratch,
    main: Writer,
    code: Writer,
    lint: Writer,
    #[cfg(feature = "daemon-allocator")]
    requester: (Mutex<bool>, Condvar),
    busy: AtomicBool,
    closed: AtomicBool,
    forget: Forget,
    beside: beside::Beside,
    again: again::Again,
    /// Holds the next registration inside its transaction, then commits or not.
    #[cfg(test)]
    pub(crate) hold: std::sync::Mutex<Option<std::sync::mpsc::Receiver<bool>>>,
}

pub(crate) const UNANSWERED: &str =
    "a store write gave no answer; the daemon stops, the next one starts from the stored state";
const FINISH: Duration = Duration::from_secs(10);

impl Owner {
    pub fn new(scratch: &Scratch, writers: &Writers, forget: Forget) -> Self {
        Self {
            scratch: scratch.clone(),
            main: writers.writer(StoreKind::Main),
            code: writers.writer(StoreKind::Code),
            lint: writers.writer(StoreKind::Lint),
            #[cfg(feature = "daemon-allocator")]
            requester: Default::default(),
            busy: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            forget,
            beside: Default::default(),
            again: Default::default(),
            #[cfg(test)]
            hold: Default::default(),
        }
    }

    /// An admitted write lost its proof. The live service must drain and exit.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Serialize only live requester snapshots and binds. Then wait for the
    /// mutation that runs, such as another session's start (032-593): this
    /// hook has read nothing yet. A Busy from work still wins.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn live_requester<T>(
        &self,
        deadline: Instant,
        work: impl FnOnce() -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        crate::took::part(crate::took::Part::Turn, || self.in_line(deadline, work))
    }

    #[cfg(feature = "daemon-allocator")]
    fn in_line<T>(
        &self,
        deadline: Instant,
        work: impl FnOnce() -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        let (reading, ready) = &self.requester;
        let mut active = reading.lock().unwrap();
        while *active {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or(Refusal::Unavailable)?;
            #[cfg(test)]
            if let Some(waiting) = PIN_WAIT.take() {
                waiting.send(()).unwrap();
            }
            active = ready.wait_timeout(active, remaining).unwrap().0;
        }
        *active = true;
        drop(active);
        let result = loop {
            match self.enter(deadline) {
                Err(Refusal::Busy) if Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                Err(refusal) => break Err(refusal),
                Ok(()) => break self.leave(deadline, work()),
            }
        };
        *reading.lock().unwrap() = false;
        ready.notify_all();
        result
    }

    /// Also use this admission for restoring durable pins into a new authority.
    /// A competing operation fails fast. No registry lock held during the work.
    pub fn exclusive<T>(
        &self,
        deadline: Instant,
        work: impl FnOnce() -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        self.enter(deadline)?;
        self.leave(deadline, work())
    }

    fn enter(&self, deadline: Instant) -> Result<(), Refusal> {
        timely(deadline)?;
        if self.busy.swap(true, Ordering::Acquire) {
            return Err(Refusal::Busy);
        }
        if self.closed.load(Ordering::Acquire) {
            self.busy.store(false, Ordering::Release);
            return Err(Refusal::Unavailable);
        }
        Ok(())
    }

    fn leave<T>(&self, deadline: Instant, result: Result<T, Refusal>) -> Result<T, Refusal> {
        self.busy.store(false, Ordering::Release);
        timely(deadline)?;
        result
    }
}

fn timely(deadline: Instant) -> Result<(), Refusal> {
    if Instant::now() >= deadline {
        Err(Refusal::Unavailable)
    } else {
        Ok(())
    }
}

/// The session scope spans *all* worktree registrations of this clone.
pub enum Scope<'a> {
    One(&'a Key),
    Session(&'a str),
}

/// Live registry callbacks under lifecycle exclusion, never inside SQL.
pub trait Fence {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, deadline: Instant) -> Result<(), Refusal>;
    fn bind(&mut self, pin: &Pin) -> Result<(), Refusal>;
    /// Release free waiter locks for explicit ends and expiry, not a startup sweep.
    fn departed(&mut self, pins: &[Pin]) -> Result<(), Refusal>;
}

/// Only for the lifetime owner with no other pin producers.
pub struct Offline;
impl Fence for Offline {
    fn departed(&mut self, _: &[Pin]) -> Result<(), Refusal> {
        Ok(())
    }
    fn revoke_and_drain(&mut self, _: Scope<'_>, _: Instant) -> Result<(), Refusal> {
        Ok(())
    }
    fn bind(&mut self, _: &Pin) -> Result<(), Refusal> {
        Ok(())
    }
}

impl Owner {
    fn worktree(&self, root: &Path) -> Result<String, Refusal> {
        self.scratch
            .validate_root(root)
            .map_err(|_| Refusal::Invalid)?;
        Ok(worktree_id_of_real_path(
            root.to_str().ok_or(Refusal::Invalid)?,
        ))
    }

    fn resolve(&self, key: &Key) -> Result<Option<Pin>, Refusal> {
        writer::snapshot(&self.scratch, StoreKind::Main, |tx| key.resolve(tx))
            .map_err(|_| Refusal::Failed)
    }

    // Keep exclusion through the completion of every write that has begun, even
    // on client loss. One still queued at the deadline is withdrawn instead.
    // Only a write without an answer closes admission until owner restart.
    fn submit<T: Send + 'static>(
        &self,
        writer: &Writer,
        job: Job<T>,
        end: Instant,
    ) -> Result<T, Refusal> {
        self.submit_while(writer, job, end, false)
    }

    /// `submit`, again until `end` while another process writes to that store
    /// (032-595). For a session's own writes, which nobody repeats.
    fn persist<T: Send + 'static>(
        &self,
        writer: &Writer,
        job: Job<T>,
        end: Instant,
    ) -> Result<T, Refusal> {
        self.submit_while(writer, job, end, true)
    }

    fn submit_while<T: Send + 'static>(
        &self,
        writer: &Writer,
        mut job: Job<T>,
        end: Instant,
        again: bool,
    ) -> Result<T, Refusal> {
        loop {
            timely(end)?;
            if self.closed.load(Ordering::Acquire) {
                return Err(Refusal::Unavailable);
            }
            let worktree = job.worktree();
            let ticket = writer.submit(job).map_err(|e| match e {
                Rejected::Full(_) => Refusal::Busy,
                Rejected::Closed(_) => Refusal::Unavailable,
            })?;
            match ticket.settle(end) {
                Some(Completion::Committed(v)) => return Ok(v),
                // Nothing began, and the writer slept between its own tries.
                Some(Completion::RolledBack { job: same, error })
                    if again && error.kind() == io::ErrorKind::WouldBlock =>
                {
                    job = same;
                }
                Some(Completion::RolledBack { error, .. }) => {
                    // A session without its registration hears nothing more.
                    // rusqlite's own text for it speaks of a read-only query.
                    let refused = rusqlite::Error::InvalidQuery.to_string();
                    let error = (error.to_string()).replace(&refused, "a check in it refused");
                    let text = format!("a session's record was not written: {error}");
                    self.scratch.log_later(&worktree, text);
                    return Err(Refusal::Failed);
                }
                None if !writer.stuck() => return Err(Refusal::Unavailable),
                _ => {
                    self.closed.store(true, Ordering::Release);
                    self.scratch.log(&worktree, UNANSWERED);
                    return Err(Refusal::Unavailable);
                }
            }
        }
    }

    /// The Main write is stored. Finish the rest even when its hook has gone:
    /// a registration without its side lines refuses every later hook.
    fn finish_by(end: Instant) -> Instant {
        end.max(Instant::now() + FINISH)
    }
}

fn identity(worktree: &str, hook: &Hook<Lifecycle>) -> Result<Key, Refusal> {
    hook.encode()?;
    Key::new(
        worktree,
        hook.session.as_str().ok_or(Refusal::Invalid)?,
        hook.agent.as_str().ok_or(Refusal::Invalid)?,
    )
    .map_err(|_| Refusal::Invalid)
}

fn check_root(worktree: &str, key: &Key) -> Result<(), Refusal> {
    if key.identity().worktree_id != worktree {
        Err(Refusal::Invalid)
    } else {
        Ok(())
    }
}

#[cfg(all(test, feature = "daemon-allocator"))]
thread_local! {
    pub(crate) static PIN_ENTER: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    pub(crate) static PIN_WAIT: std::cell::Cell<Option<std::sync::mpsc::Sender<()>>> = const { std::cell::Cell::new(None) };
}
