//! The code store's rows of a worktree, read while its first registration of
//! this daemon runs (032-714). The write that follows reads the same rows, one
//! place on the disk for each source file: 0.6 to 0.9 s with nothing in memory.
use super::Owner;
#[cfg(test)]
use crate::scratch::Scratch;
use crate::surfaces::{self, Complexity};
use squeal_store::repos::Consumer;
use std::{collections::HashSet, sync::Mutex, thread};

#[derive(Default)]
pub(super) struct Beside {
    /// `None` without a service: a call that ends must leave no reader behind.
    begun: Option<Mutex<HashSet<String>>>,
    #[cfg(test)]
    pub(super) watch: Mutex<Option<Watch>>,
}

/// Holds the next read until it is told where to read, then tells whether it
/// was good.
#[cfg(test)]
pub(crate) struct Watch {
    pub hold: std::sync::mpsc::Receiver<Scratch>,
    pub ended: std::sync::mpsc::Sender<bool>,
}

impl Owner {
    /// For the owner of a service, which lives longer than such a read.
    pub(crate) fn reading_beside(mut self) -> Self {
        self.beside.begun = Some(Mutex::default());
        self
    }

    /// Only fills the memory of the operating system. Nobody waits for it, and
    /// its result and its errors go nowhere: the write reads for itself.
    pub(super) fn read_beside(&self, consumer: &Consumer, policy: Complexity) {
        let Some(begun) = &self.beside.begun else {
            return;
        };
        if !(begun.lock().unwrap()).insert(consumer.worktree_id.clone()) {
            return;
        }
        #[cfg(test)]
        let watch = self.beside.watch.lock().unwrap().take();
        let (scratch, consumer) = (self.scratch.clone(), consumer.clone());
        let read = move || {
            #[cfg(test)]
            let scratch = (watch.as_ref()).map_or(scratch, |w| w.hold.recv().unwrap());
            let _read = surfaces::read_code(&scratch, &consumer, policy);
            #[cfg(test)]
            if let Some(watch) = watch {
                watch.ended.send(_read.is_ok()).unwrap();
            }
        };
        // Without a thread the write reads alone, as before.
        let _ = thread::Builder::new().name("code-rows".into()).spawn(read);
    }

    #[cfg(test)]
    pub(crate) fn watch_beside(&self, watch: Watch) {
        *self.beside.watch.lock().unwrap() = Some(watch);
    }
}
