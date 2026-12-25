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
    /// How long a comparison took, `whole` if it ended before its deadline.
    pub fn compared(&self, took: Duration, whole: bool) {
        let last = Duration::from_millis(self.shared.compared.load(Ordering::Relaxed));
        let ms = u64::try_from(counted(last, took, whole).as_millis()).unwrap_or(u64::MAX);
        self.shared.compared.store(ms, Ordering::Relaxed);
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

/// What the hooks take as the time of a comparison, after `last`. One that was
/// cut off took at least this long, and without a hint that it is slow that is
/// all there is to go by. But after a quick one it was a wait, for a git or a
/// disk that is busy. As a slow comparison it would make the next hook with
/// news leave out its early look and wait to its own end (032-699). Nothing is
/// lost where they are slow from now on: a hook asks early then, and the next
/// one that ends, at a Stop at the latest, tells how long it took.
fn counted(last: Duration, took: Duration, whole: bool) -> Duration {
    if whole {
        // Zero means that none has ended yet.
        return took.max(Duration::from_millis(1));
    }
    let quick = !last.is_zero() && last < SLOW.start;
    if quick && SLOW.contains(&took) {
        return last;
    }
    last.max(took)
}

#[test]
fn a_cut_comparison_is_slow_only_where_the_last_was_not_quick() {
    let ms = Duration::from_millis;
    let after = |last, took| counted(ms(last), ms(took), false);
    // The wait of a hook for a busy git, after an ordinary comparison.
    assert_eq!(after(10, 590), ms(10));
    assert_eq!(after(199, 799), ms(199));
    // None ended yet, or the last was slow as well (032-549).
    assert_eq!(after(0, 590), ms(590));
    assert_eq!(after(200, 590), ms(590));
    assert_eq!(after(700, 590), ms(700));
    // Too slow to end in any hook: that one asks early anyway (032-625).
    assert_eq!(after(10, 800), ms(800));
    assert_eq!(after(1500, 590), ms(1500));
    // One that ended always counts.
    for last in [0, 10, 590, 1500] {
        assert_eq!(counted(ms(last), ms(300), true), ms(300));
        assert_eq!(counted(ms(last), ms(0), true), ms(1));
    }
}
