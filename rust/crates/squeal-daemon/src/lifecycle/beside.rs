//! What the first registration of a worktree in this daemon reads from the disk,
//! read beside it (032-714). With nothing in memory, 46,000 checks alone took it
//! 0.9 s.
use super::Owner;
use crate::writer::Ahead;
use squeal_store::StoreKind;
use std::{collections::HashSet, sync::Mutex, thread};

pub(super) const STATES: Ahead = Ahead {
    store: StoreKind::Main,
    // By number, some may be empty: the list of the ids is itself as
    // slow to read as a third of the rows.
    parts: "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<255),
        e(first,last) AS (SELECT
            (SELECT min(check_id) FROM known_states WHERE worktree_id=?1),
            (SELECT max(check_id) FROM known_states WHERE worktree_id=?1))
        SELECT first+i*(last-first+256)/256,first+(i+1)*(last-first+256)/256-1
        FROM e CROSS JOIN n WHERE first IS NOT NULL",
    rows: "SELECT count(*),sum(length(s.validity)+length(c.full_name))
        FROM known_states s CROSS JOIN checks c ON c.id=s.check_id
        WHERE s.worktree_id=? AND s.check_id BETWEEN ? AND ?",
};
const COUNTED: Ahead = Ahead {
    store: StoreKind::Code,
    parts: "SELECT min(path),max(path) FROM
        (SELECT path,row_number() OVER (ORDER BY path)/128 AS part
         FROM files WHERE worktree_id=?1) GROUP BY part",
    rows: "SELECT count(c.blob)
        FROM files f LEFT JOIN counts c INDEXED BY counts_keys USING(blob,language,counter_version)
        WHERE f.worktree_id=? AND f.path BETWEEN ? AND ?",
};
const PARTS: [Ahead; 2] = [STATES, COUNTED];

#[derive(Default)]
pub(super) struct Beside {
    /// `None` without a service: a call that ends must leave no reader behind.
    begun: Option<Mutex<HashSet<String>>>,
    #[cfg(test)]
    pub(super) watch: Mutex<Option<Watch>>,
}

/// Holds the next read until it is told where to read, then tells how many
/// rows of each store it read.
#[cfg(test)]
pub(crate) struct Watch {
    pub hold: std::sync::mpsc::Receiver<crate::scratch::Scratch>,
    pub ended: std::sync::mpsc::Sender<Option<Vec<i64>>>,
}

impl Beside {
    pub(super) fn of_service(&self) -> bool {
        self.begun.is_some()
    }
}

impl Owner {
    /// For the owner of a service, which lives longer than such a read.
    pub(crate) fn reading_beside(mut self) -> Self {
        self.beside.begun = Some(Mutex::default());
        self
    }

    /// Only fills the memory of the operating system. Nobody waits for it, and
    /// its result and its errors go nowhere: the registration reads for itself.
    pub(crate) fn read_beside(&self, worktree: &str) {
        let Some(begun) = &self.beside.begun else {
            return;
        };
        if !begun.lock().unwrap().insert(worktree.to_owned()) {
            return;
        }
        #[cfg(test)]
        let watch = self.beside.watch.lock().unwrap().take();
        let (scratch, worktree) = (self.scratch.clone(), worktree.to_owned());
        let ended = self.again.ended.clone();
        let file = self.ahead(&worktree);
        let read = move || {
            #[cfg(test)]
            let scratch = (watch.as_ref()).map_or(scratch, |w| w.hold.recv().unwrap());
            let _read = thread::scope(|scope| {
                let read = |part: &'static Ahead| {
                    let read = || {
                        // Eight readers of a store in good order are slower than
                        // one: the system no longer sees what comes next.
                        if let (StoreKind::Main, Some((job, _one))) = (part.store, &file) {
                            let _ = job.file();
                        }
                        part.read(&scratch, &worktree, &ended)
                    };
                    thread::Builder::new().spawn_scoped(scope, read).ok()
                };
                let parts = PARTS.each_ref().map(read);
                parts.map(|part| part?.join().ok()?.ok())
            });
            #[cfg(test)]
            if let Some(watch) = watch {
                watch.ended.send(_read.into_iter().collect()).unwrap();
            }
        };
        // Without a thread the registration reads alone, as before.
        let _ = thread::Builder::new()
            .name("read-beside".into())
            .spawn(read);
    }

    #[cfg(test)]
    pub(crate) fn watch_beside(&self, watch: Watch) {
        *self.beside.watch.lock().unwrap() = Some(watch);
    }
}
