//! Ends the long sleep of a worktree's owner (032-591). The owner sleeps in
//! `poll` on this bell and on the descriptors of its watch and its runners.
//! Whoever changes something that the owner must see rings after the change.
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
};
use std::{
    io::{self, Read, Write},
    os::{fd::BorrowedFd, unix::net::UnixStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst, fence},
    },
    time::Duration,
};

pub(crate) struct Bell {
    /// The owner sleeps, or is about to: a change must write to `wire`.
    asleep: AtomicBool,
    rung: AtomicBool,
    wire: UnixStream,
    /// A change is then only found at the end of the sleep.
    #[cfg(test)]
    pub deaf: AtomicBool,
}

impl Bell {
    /// The bell, and the end that only the sleeper reads.
    pub fn new() -> io::Result<(Arc<Self>, Sleeper)> {
        let (wire, end) = UnixStream::pair()?;
        wire.set_nonblocking(true)?;
        end.set_nonblocking(true)?;
        let bell = Arc::new(Self {
            asleep: AtomicBool::new(false),
            rung: AtomicBool::new(false),
            wire,
            #[cfg(test)]
            deaf: AtomicBool::new(false),
        });
        Ok((bell.clone(), Sleeper { bell, end }))
    }
    /// A change from now on ends a sleep, or the timer finds it.
    #[cfg(test)]
    pub fn asleep(&self) -> bool {
        self.asleep.load(SeqCst)
    }
    /// Something changed. Never blocks.
    pub fn ring(&self) {
        #[cfg(test)]
        if self.deaf.load(SeqCst) {
            return;
        }
        self.rung.store(true, SeqCst);
        self.knock();
    }
    /// The change is in the owner's mailbox already: only end its sleep.
    /// Costs no system call while the owner is awake.
    pub fn knock(&self) {
        // Either this sees the sleeper, or the sleeper sees the change.
        fence(SeqCst);
        #[cfg(test)]
        if self.deaf.load(SeqCst) {
            return;
        }
        if self.asleep.load(SeqCst) {
            // A full wire wakes it as well.
            let _ = (&self.wire).write(&[1]);
        }
    }
}

pub(crate) struct Sleeper {
    bell: Arc<Bell>,
    end: UnixStream,
}

impl Sleeper {
    /// Whether it rang since the last call.
    pub fn rang(&self) -> bool {
        self.bell.rung.swap(false, SeqCst)
    }
    /// Sleeps until a ring, a knock, input or an end on one of `others`, or
    /// for `at_most`. `ready` is asked once the bell would be heard: a change
    /// from before that ends the sleep too. Returns whether a change ended it.
    pub fn sleep(
        &self,
        others: &[BorrowedFd<'_>],
        at_most: Duration,
        ready: impl FnOnce() -> bool,
    ) -> io::Result<bool> {
        self.bell.asleep.store(true, SeqCst);
        fence(SeqCst);
        let woken = if self.bell.rung.load(SeqCst) || ready() {
            Ok(true)
        } else {
            self.wait(others, at_most)
        };
        self.bell.asleep.store(false, SeqCst);
        while matches!((&self.end).read(&mut [0; 64]), Ok(n) if n > 0) {}
        woken
    }
    fn wait(&self, others: &[BorrowedFd<'_>], at_most: Duration) -> io::Result<bool> {
        let mut fds = vec![PollFd::new(&self.end, PollFlags::IN)];
        fds.extend(others.iter().map(|fd| PollFd::new(fd, PollFlags::IN)));
        let limit = Timespec::try_from(at_most).map_err(io::Error::other)?;
        match poll(&mut fds, Some(&limit)) {
            Ok(n) => Ok(n > 0),
            // The caller looks around and sleeps again.
            Err(Errno::INTR) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
#[path = "../tests/registration/bell.rs"]
mod tests;
