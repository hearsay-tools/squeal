//! 032-1085: another worktree stores a result after this one has listed. The
//! daemon tells which files at which keys, and nothing is read for that. Where
//! one of them has no result here at that very key, the files are listed once
//! more: that listing makes the keys from the disk as it is then and reads the
//! store, by the one way there is (`peer_results`). No walk is asked for again.
//!
//! A worktree at rest is told nothing and stays there. Whatever ends its rest
//! begins a listing, and that one looks for every file without a result.
use super::*;

/// The files of one run are told together, and more often come soon after.
const GATHER_MS: u64 = 1_000;
/// Each time costs a listing and a save, in every worktree that waits.
const EVERY_MS: u64 = 10_000;

#[derive(Default)]
pub(super) struct Later {
    /// Told since the last look at the store, with their keys.
    files: HashMap<TestFileRef, String>,
    /// Any file: this worktree was at rest, or was not told all.
    all: bool,
    /// Those that the listing under way has looked for.
    asked: HashSet<TestFileRef>,
    /// Failures of other worktrees that came later. A run here confirms them,
    /// at the file's normal priority: nobody here has edited for it.
    confirm: HashSet<TestFileRef>,
    /// When the first of `files` came, and the last listing for them began.
    since: Option<u64>,
    last: Option<u64>,
}

impl Later {
    pub fn any(&mut self) {
        self.all = true;
    }
    /// Whether the store may have a result for this file that no listing saw.
    pub fn wants(&self, file: &TestFileRef) -> bool {
        self.all || self.files.contains_key(file) || self.asked.contains(file)
    }
    pub fn confirms(&mut self, file: &TestFileRef) {
        self.confirm.insert(file.clone());
    }
    /// Once, when the run is queued.
    pub fn confirmed(&mut self, file: &TestFileRef) -> bool {
        self.confirm.remove(file)
    }
    /// The store was read for all files. What is told from here on is newer.
    pub fn looked(&mut self) {
        self.asked.extend(self.files.drain().map(|(file, _)| file));
    }
    /// That listing is published. Until then another one may have to look.
    pub fn published(&mut self) {
        self.asked.clear();
        self.all = false;
        if self.files.is_empty() {
            self.since = None;
        }
    }
}

impl WorktreeEngine {
    /// Another worktree of the clone has stored results for these files at
    /// these keys. None: for some, and nobody knows which.
    pub fn stored_elsewhere(&mut self, now: u64, told: Option<&[(TestFileRef, String)]>) {
        if self.state == State::Quiet {
            return; // `quiet` has asked for all.
        }
        match told {
            Some(files) => self.later.files.extend(files.iter().cloned()),
            None => self.later.all = true,
        }
        self.later.since.get_or_insert(now);
    }

    /// Lists once more if a file without a result here can get one that way.
    pub fn take_later(&mut self, now: u64) -> bool {
        let due = |l: &Later| {
            l.since
                .is_some_and(|at| now >= at.saturating_add(GATHER_MS))
                && l.last.is_none_or(|at| now >= at.saturating_add(EVERY_MS))
        };
        // An unsent run would be dropped by a listing and count as crashed. A
        // runner that cannot keep its walks gets them with its next listing.
        if !due(&self.later)
            || !self.control().ready
            || !self.can_grow_files()
            || self.flights.iter().any(|f| f.unsent.is_some())
        {
            return false;
        }
        let mut later = std::mem::take(&mut self.later);
        let lacks = |file: &TestFileRef, key: &str| {
            let known = self.outcomes.known(&self.ledger, file);
            let id = self.inventory.id(&self.ledger, file);
            let runs = id.and_then(|id| self.scheduler.state(id));
            !key.is_empty()
                && known.is_none_or(|k| k.key.as_deref() != Some(key))
                && !matches!(runs, Some((_, Phase::Running(_))))
                && !self.forced(file)
        };
        // Told at another key: the listing that gives a file that key looks.
        let index = self.inventory.index.as_ref().unwrap();
        (later.files).retain(|f, k| {
            index.get(&self.ledger, f).is_some_and(|key| key.key == *k) && lacks(f, k)
        });
        let any = !later.files.is_empty()
            || later.all
                && (self.inventory.rows())
                    .any(|(id, _, key)| lacks(&self.inventory.file(&self.ledger, id), &key.key));
        if any {
            later.last = Some(now);
        } else {
            later.all = false;
        }
        later.since = None;
        self.later = later;
        if any {
            self.regrow();
        }
        any
    }
}
