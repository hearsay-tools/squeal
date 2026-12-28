//! One receipt between the pool's first connect and the owner's handoff.
//! No lock spans a disk or network call. A failed connect drops its sender.
use crate::tree_wire::{TreeEntry, TreeMode, TreeWrite};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, mpsc},
    task::Poll,
};

pub type Blobs = HashMap<String, (String, TreeMode)>;

#[derive(Default)]
enum State {
    Prepared,
    Reading(mpsc::Receiver<Option<Blobs>>),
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
    pub(super) fn begin(&self) -> Option<mpsc::Sender<Option<Blobs>>> {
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
        Poll::Ready(receipt.is_none_or(|sent| sent.is_some_and(matches)))
    }
}

pub(super) fn sent(
    entries: Vec<TreeEntry>,
    mut blobs: Blobs,
    writes: &[TreeWrite],
) -> Option<Blobs> {
    let native = !blobs.is_empty();
    if !native {
        for e in &entries {
            blobs.insert(e.path.as_str()?.into(), (e.blob.as_str()?.into(), e.mode));
        }
    }
    for w in writes {
        for path in &w.removed {
            blobs.remove(path.as_str()?);
        }
        for f in &w.files {
            let entry = &f.entry;
            if native {
                // The second read has only the wire id. A changed write
                // invalidates the first read's native hash.
                let i = entries.binary_search_by(|e| e.path.cmp(&entry.path)).ok()?;
                if entries[i] != *entry {
                    return None;
                }
            } else {
                blobs.insert(
                    entry.path.as_str()?.into(),
                    (entry.blob.as_str()?.into(), entry.mode),
                );
            }
        }
    }
    Some(blobs)
}
