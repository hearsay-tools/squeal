//! No retry timers or detached submitters: dropping a request stops all retries.
use crate::writer::{Completion, Job, Rejected, Ticket, Writer};
use std::{
    io, thread,
    time::{Duration, Instant},
};

/// Without a job that got the store or a statement at work. A checkpoint of
/// the log shows neither, nor does a long write of another process: ending
/// the engine then would lose the runs of the whole clone.
const LIMIT: Duration = Duration::from_secs(30);

/// A write that is slow is not lost: count only the time without progress.
struct Patience {
    limit: Duration,
    until: Instant,
    beats: Option<u64>,
}
impl Patience {
    fn new(limit: Duration) -> Self {
        Self {
            limit,
            until: Instant::now() + limit,
            beats: None,
        }
    }
    fn check(&mut self, writer: &Writer) -> io::Result<()> {
        let beats = Some(writer.beats());
        if self.beats != beats {
            self.beats = beats;
            self.until = Instant::now() + self.limit;
        }
        if Instant::now() >= self.until {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("the store's writer made no progress for {:?}", self.limit),
            ));
        }
        Ok(())
    }
}

enum State<T> {
    Submit(Job<T>),
    Wait(Ticket<T>),
}

pub(crate) enum Step<T> {
    Pending(Request<T>),
    Committed(T),
}

pub(crate) struct Request<T> {
    state: State<T>,
    patience: Patience,
}

fn closed() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "journal writer closed")
}

impl<T: Send + 'static> Request<T> {
    pub fn new(job: Job<T>) -> Self {
        Self {
            state: State::Submit(job),
            patience: Patience::new(LIMIT),
        }
    }

    pub fn poll(mut self, writer: &Writer) -> io::Result<Step<T>> {
        self.patience.check(writer)?;
        self.state = match self.state {
            State::Submit(job) => match writer.submit(job) {
                Ok(ticket) => State::Wait(ticket),
                Err(Rejected::Full(job)) => State::Submit(job),
                Err(Rejected::Closed(_)) => return Err(closed()),
            },
            State::Wait(mut ticket) => match ticket.poll() {
                None => State::Wait(ticket),
                Some(Completion::Committed(reply)) => return Ok(Step::Committed(reply)),
                Some(Completion::RolledBack { job, error })
                    if error.kind() == io::ErrorKind::WouldBlock =>
                {
                    State::Submit(job)
                }
                Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
                    return Err(error);
                }
            },
        };
        Ok(Step::Pending(self))
    }

    // Registration only. Never block an engine on a pending batch.
    pub fn wait(mut self, writer: &Writer) -> io::Result<T> {
        loop {
            self = match self.poll(writer)? {
                Step::Committed(value) => return Ok(value),
                Step::Pending(pending) => pending,
            };
            thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Call only after all producers for this worktree id have stopped, also on panic.
/// Any error leaves retirement unproven. Do not release capacity or replace the owner.
pub fn fence(writer: &Writer, worktree: &str) -> io::Result<()> {
    let mut patience = Patience::new(LIMIT);
    let mut ticket = None;
    loop {
        patience.check(writer)?;
        if let Some(t) = &mut ticket {
            match Ticket::poll(t) {
                None => (),
                Some(Completion::Committed(())) => return Ok(()),
                Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
                    return Err(error);
                }
            }
        } else {
            match writer.fence(worktree) {
                Ok(t) => ticket = Some(t),
                Err(Rejected::Full(())) => (),
                Err(Rejected::Closed(())) => return Err(closed()),
            }
        }
        thread::sleep(Duration::from_millis(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scratch::Scratch, writer::Priority, writer::Writers};
    use squeal_store::StoreKind;
    use std::{fs, os::unix::fs::PermissionsExt};

    /// 032-546. A listing took longer than the limit to publish on a large
    /// store. The registration ended, though the write went on and committed.
    #[test]
    fn only_a_write_without_progress_is_given_up() {
        const LIMIT: Duration = Duration::from_millis(150);
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        crate::common::git(&root, &["init", "-q"]);
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let writer = writers.writer(StoreKind::Main);
        let run = |job| {
            let mut request = Request::new(job);
            request.patience = Patience::new(LIMIT);
            request.wait(&writer)
        };
        let slow = run(Job::new("a", Priority::Reconcile, |tx| {
            let start = Instant::now();
            while start.elapsed() < 4 * LIMIT {
                let sql = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n
                    WHERE i<9999) SELECT count(*) FROM n";
                tx.query_row(sql, [], |r| r.get::<_, i64>(0))?;
            }
            Ok(1)
        }));
        assert_eq!(slow.unwrap(), 1);
        let stuck = run(Job::new("a", Priority::Reconcile, |_| {
            thread::sleep(4 * LIMIT);
            Ok(2)
        }));
        let error = stuck.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert_eq!(
            error.to_string(),
            "the store's writer made no progress for 150ms"
        );
        writers.close().unwrap();
    }
}
