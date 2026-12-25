//! What the owner waits on between two steps.
use super::*;
use crate::bell::Sleeper;
use std::{cell::Cell, os::fd::BorrowedFd, sync::mpsc::RecvTimeoutError};

pub(super) enum Mail {
    Call(Call),
    /// The shared test pool answered (032-556).
    Answered,
}

pub(in crate::registration) struct Mailbox {
    pub trace: Arc<trace::Trace>,
    shared: Arc<Shared>,
    rx: Receiver<Mail>,
    tx: SyncSender<Mail>,
    answered: Arc<AtomicBool>,
    told: Cell<bool>,
    sleeper: Sleeper,
}

impl Mailbox {
    pub(super) fn new(
        shared: Arc<Shared>,
        trace: Arc<trace::Trace>,
        sleeper: Sleeper,
    ) -> (SyncSender<Mail>, Self) {
        let (tx, rx) = mpsc::sync_channel(16);
        let mail = Self {
            trace,
            shared,
            rx,
            tx: tx.clone(),
            answered: Arc::default(),
            told: Cell::default(),
            sleeper,
        };
        (tx, mail)
    }
    /// Ends the wait of `next` at once, or the next one. Without it the owner
    /// looks for the pool's answer every 25 ms, and each run starts that much
    /// after the result before it. At most one is in the mailbox, and a full
    /// one needs none.
    pub fn alarm(&self) -> impl Fn() + Send + Sync + 'static {
        let (tx, answered) = (self.tx.clone(), self.answered.clone());
        let bell = self.shared.bell.clone();
        move || {
            if !answered.swap(true, Ordering::AcqRel) && tx.try_send(Mail::Answered).is_err() {
                answered.store(false, Ordering::Release);
            }
            bell.knock();
        }
    }
    /// The next request, None after `delay` or an answer of the pool.
    /// `stopped` tells the end: this mailbox keeps a sender of its own.
    pub fn next(&self, delay: Duration) -> Option<Call> {
        // What rang before the step is seen by the step.
        self.sleeper.rang();
        match self.rx.recv_timeout(delay) {
            Ok(mail) => self.open(mail),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => None,
        }
    }
    /// `next` for a worktree with nothing under way (032-591): also ends at
    /// input on one of `inputs` and at each ring of the bell.
    pub fn rest(&self, inputs: &[BorrowedFd<'_>], at_most: Duration) -> Option<Call> {
        #[cfg(test)]
        let inputs = &self.shared.rests.heard(inputs);
        let mut mail = None;
        let slept = self.sleeper.sleep(inputs, at_most, || {
            #[cfg(test)]
            if self.shared.bell.deaf.load(Ordering::SeqCst) {
                return false;
            }
            mail = self.rx.try_recv().ok();
            mail.is_some()
        });
        #[cfg(test)]
        self.shared.rests.slept(matches!(slept, Ok(true)));
        self.sleeper.rang();
        if slept.is_err() {
            return self.next(at_most.min(Duration::from_millis(25)));
        }
        let mail = mail.or_else(|| self.rx.try_recv().ok());
        mail.and_then(|mail| self.open(mail))
    }
    fn open(&self, mail: Mail) -> Option<Call> {
        match mail {
            Mail::Call(call) => Some(call),
            Mail::Answered => {
                // Before the step: an answer after this one wakes again.
                self.answered.store(false, Ordering::Release);
                self.told.set(true);
                #[cfg(test)]
                self.shared.answers.fetch_add(1, Ordering::Relaxed);
                None
            }
        }
    }
    /// The pool has answered since the last look.
    pub fn pool_answered(&self) -> bool {
        self.told.take()
    }
    #[cfg(test)]
    pub fn turned(&self) {
        self.shared.rests.turned();
    }
    /// Ends `rest`. For what is not a request and not an answer of the pool.
    pub fn bell(&self) -> &Arc<Bell> {
        &self.shared.bell
    }
    pub fn seen(&self) -> Arc<Published> {
        self.shared.seen.clone()
    }
    /// One that ended at its deadline took at least this long.
    pub fn compared(&self, took: Duration, whole: bool) {
        let ms = u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
        if whole {
            self.shared.compared.store(ms, Ordering::Relaxed);
        } else {
            self.shared.compared.fetch_max(ms, Ordering::Relaxed);
        }
    }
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
