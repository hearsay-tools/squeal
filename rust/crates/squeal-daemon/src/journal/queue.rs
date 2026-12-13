//! No retry timers or detached submitters: dropping a request stops all retries.
use crate::writer::{Completion, Job, Rejected, Ticket, Writer};
use std::{
    io, thread,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(5);

enum State<T> {
    Submit(Job<T>),
    Wait(Ticket<T>),
}

pub(super) enum Step<T> {
    Pending(Request<T>),
    Committed(T),
}

pub(super) struct Request<T> {
    state: State<T>,
    retries: u8,
    deadline: Instant,
}

fn budget(deadline: Instant) -> io::Result<()> {
    if Instant::now() >= deadline {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "journal writer deadline",
        ));
    }
    Ok(())
}
fn closed() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "journal writer closed")
}

impl<T: Send + 'static> Request<T> {
    pub fn new(job: Job<T>) -> Self {
        Self {
            state: State::Submit(job),
            retries: 0,
            deadline: Instant::now() + LIMIT,
        }
    }

    pub fn poll(mut self, writer: &Writer) -> io::Result<Step<T>> {
        budget(self.deadline)?;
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
                    if error.kind() == io::ErrorKind::WouldBlock && self.retries < 2 =>
                {
                    self.retries += 1;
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
    let deadline = Instant::now() + LIMIT;
    let mut ticket = None;
    loop {
        budget(deadline)?;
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
