//! One receipt between the pool's first connect and the owner's handoff.
//! No lock spans a disk or network call. A failed connect drops its sender.
use crate::tree::Blobs;
use std::{
    sync::{Arc, Mutex, mpsc},
    task::Poll,
};

#[derive(Default)]
enum State {
    Prepared,
    Reading(mpsc::Receiver<Blobs>),
    #[default]
    Active,
}
#[derive(Clone, Default)]
pub(crate) struct Export(Arc<Mutex<State>>);

impl Export {
    pub(crate) fn new(active: bool) -> Self {
        Self(Arc::new(Mutex::new(if active {
            State::Active
        } else {
            State::Prepared
        })))
    }
    pub(super) fn begin(&self) -> Option<mpsc::Sender<Blobs>> {
        let mut state = self.0.lock().unwrap();
        if matches!(*state, State::Active) {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        *state = State::Reading(rx);
        Some(tx)
    }
    pub(crate) fn dismiss(&self) {
        *self.0.lock().unwrap() = State::Active;
    }
    pub(crate) fn activate(&self, matches: impl FnOnce(Blobs) -> bool) -> Poll<bool> {
        let mut state = self.0.lock().unwrap();
        let receipt = match &*state {
            State::Reading(rx) => match rx.try_recv() {
                Ok(blobs) => Some(blobs),
                Err(mpsc::TryRecvError::Empty) => return Poll::Pending,
                Err(mpsc::TryRecvError::Disconnected) => None,
            },
            _ => None,
        };
        *state = State::Active;
        drop(state);
        Poll::Ready(receipt.is_none_or(matches))
    }
}

#[test]
fn a_crossed_export_must_finish_before_handoff() {
    let export = Export::new(false);
    let reading = export.begin().unwrap();
    assert!(export.activate(|_| unreachable!()).is_pending());
    reading.send(Blobs::new()).unwrap();
    assert_eq!(export.activate(|_| false), Poll::Ready(false));

    let fresh = Export::new(false);
    drop(fresh.begin().unwrap()); // failed candidate
    assert_eq!(fresh.activate(|_| unreachable!()), Poll::Ready(true));
    assert!(fresh.begin().is_none()); // active reconnect
}
