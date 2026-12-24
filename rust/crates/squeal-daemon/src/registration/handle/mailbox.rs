//! What the owner waits on between two steps.
use super::*;
use std::sync::mpsc::RecvTimeoutError;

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
}

impl Mailbox {
    pub(super) fn new(shared: Arc<Shared>, trace: Arc<trace::Trace>) -> (SyncSender<Mail>, Self) {
        let (tx, rx) = mpsc::sync_channel(16);
        let mail = Self {
            trace,
            shared,
            rx,
            tx: tx.clone(),
            answered: Arc::default(),
        };
        (tx, mail)
    }
    /// Ends the wait of `next` at once, or the next one. Without it the owner
    /// looks for the pool's answer every 25 ms, and each run starts that much
    /// after the result before it. At most one is in the mailbox, and a full
    /// one needs none.
    pub fn alarm(&self) -> impl Fn() + Send + Sync + 'static {
        let (tx, answered) = (self.tx.clone(), self.answered.clone());
        move || {
            if !answered.swap(true, Ordering::AcqRel) && tx.try_send(Mail::Answered).is_err() {
                answered.store(false, Ordering::Release);
            }
        }
    }
    /// The next request, None after `delay` or an answer of the pool.
    /// `stopped` tells the end: this mailbox keeps a sender of its own.
    pub fn next(&self, delay: Duration) -> Option<Call> {
        match self.rx.recv_timeout(delay) {
            Ok(Mail::Call(call)) => Some(call),
            Ok(Mail::Answered) => {
                // Before the step: an answer after this one wakes again.
                self.answered.store(false, Ordering::Release);
                #[cfg(test)]
                self.shared.answers.fetch_add(1, Ordering::Relaxed);
                None
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => None,
        }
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
