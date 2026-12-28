//! 032-1085: another worktree stores a result after this one has listed. The
//! daemon tells which files at which keys, and nothing is read for that. Where
//! one of them has no result here at that very key, the files are listed once
//! more: that listing makes the keys from the disk as it is then and reads the
//! store, by the one way there is (`peer_results`). No walk is asked for again.
//!
//! A worktree at rest stays there. It only remembers that a result it lacks was
//! stored. Hooks are answered from the last listing without ending the rest
//! (032-1018), so the first one after such a result asks for one listing
//! (`look_after_rest`). Whatever else ends the rest begins a listing too, and
//! that one looks for every file without a result.
use super::*;

/// A run of many files tells them bit by bit: look when it seems to be over.
const SILENT_MS: u64 = 2_000;
/// Or when it goes on for this long.
const LONGEST_MS: u64 = 30_000;
/// Each look costs a listing and a save, in every worktree that waits. So the
/// next one comes after this many times what the last one took, which grows
/// with the files, the worktrees and the load of the machine.
const PAUSE_TIMES: u64 = 20;
const PAUSE_MS: u64 = 10_000;

#[derive(Default)]
pub(super) struct Later {
    /// Told since the last look at the store, with their keys.
    files: HashMap<TestFileRef, String>,
    /// Any file: this worktree was at rest, or was not told all.
    all: bool,
    /// At rest: one that this worktree lacks was stored.
    pub missed: bool,
    /// Those that the listing under way has looked for.
    asked: HashSet<TestFileRef>,
    /// Failures of other worktrees that came later. A run here confirms them,
    /// at the file's normal priority: nobody here has edited for it.
    confirm: HashSet<TestFileRef>,
    /// When the first and the newest of `files` came.
    told: Option<(u64, u64)>,
    /// When the listing for them began, until it is published.
    began: Option<u64>,
    /// Before this no other one.
    pause: u64,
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
    pub fn published(&mut self, now: u64) {
        if let Some(began) = self.began.take() {
            let took = now.saturating_sub(began);
            self.pause = now.saturating_add((took * PAUSE_TIMES).max(PAUSE_MS));
        }
        self.asked.clear();
        self.all = false;
        self.missed = false;
        if self.files.is_empty() {
            self.told = None;
        }
    }
    fn tell(&mut self, now: u64) {
        self.told = Some((self.told.map_or(now, |(first, _)| first), now));
    }
    fn due(&self, now: u64) -> bool {
        self.began.is_none()
            && now >= self.pause
            && self.told.is_some_and(|(first, newest)| {
                now >= newest.saturating_add(SILENT_MS) || now >= first.saturating_add(LONGEST_MS)
            })
    }
}

impl WorktreeEngine {
    /// Another worktree of the clone has stored results for these files at
    /// these keys. None: for some, and nobody knows which.
    pub fn stored_elsewhere(&mut self, now: u64, told: Option<&[(TestFileRef, String)]>) {
        if self.state == State::Quiet {
            // `quiet` has asked for all: only whether it is worth a listing.
            self.later.missed |= told.is_none_or(|files| self.lacks_any(files));
            return;
        }
        match told {
            Some(files) => self.later.files.extend(files.iter().cloned()),
            None => self.later.all = true,
        }
        self.later.tell(now);
    }

    /// This file has no result here at this very key, its key now, and none is
    /// about to come from a run.
    fn lacks(&self, file: &TestFileRef, key: &str) -> bool {
        // Told at another key: the listing that gives a file that key looks.
        let index = self.inventory.index.as_ref();
        let now = index.and_then(|i| i.get(&self.ledger, file));
        let known = self.outcomes.known(&self.ledger, file);
        let id = self.inventory.id(&self.ledger, file);
        let runs = id.and_then(|id| self.scheduler.state(id));
        !key.is_empty()
            && now.is_some_and(|k| k.key == key)
            && known.is_none_or(|k| k.key.as_deref() != Some(key))
            && !matches!(runs, Some((_, Phase::Running(_))))
            && !self.forced(file)
    }
    fn lacks_any<'a>(&self, told: impl IntoIterator<Item = &'a (TestFileRef, String)>) -> bool {
        told.into_iter().any(|(file, key)| self.lacks(file, key))
    }

    /// The rest begins: does it miss something told a moment ago?
    pub(super) fn rest_later(&mut self) {
        let told = self.later.files.iter();
        self.later.missed = self.later.all || told.into_iter().any(|(f, k)| self.lacks(f, k));
        self.later.any();
    }

    /// Someone uses this worktree again. Ends its rest if it missed something.
    pub fn look_after_rest(&mut self) -> bool {
        let look = self.state == State::Quiet && std::mem::take(&mut self.later.missed);
        if look {
            self.reconcile();
        }
        look
    }

    /// Lists once more if a file without a result here can get one that way.
    pub fn take_later(&mut self, now: u64) -> bool {
        // An unsent run would be dropped by a listing and count as crashed. A
        // runner that cannot keep its walks gets them with its next listing.
        if !self.later.due(now)
            || !self.control().ready
            || !self.can_grow_files()
            || self.flights.iter().any(|f| f.unsent.is_some())
        {
            return false;
        }
        let mut later = std::mem::take(&mut self.later);
        later.files.retain(|f, k| self.lacks(f, k));
        let any = !later.files.is_empty()
            || later.all
                && (self.inventory.rows()).any(|(id, _, key)| {
                    self.lacks(&self.inventory.file(&self.ledger, id), &key.key)
                });
        if any {
            later.began = Some(now);
        } else {
            later.all = false;
        }
        later.told = None;
        self.later = later;
        if any {
            self.regrow();
        }
        any
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks of one worktree while another one tells a result every `step` ms
    /// until `end`, when a look takes `took` ms.
    fn looks(step: u64, end: u64, took: u64) -> Vec<u64> {
        let (mut later, mut looks) = (Later::default(), vec![]);
        for now in (0..end + 400_000).step_by(100) {
            if now <= end && now % step == 0 {
                later.tell(now);
            }
            if later.began.is_some_and(|at| now >= at + took) {
                let told = later.told;
                later.published(now);
                later.told = told;
            }
            if later.due(now) {
                looks.push(now);
                (later.began, later.told) = (Some(now), None);
            }
        }
        looks
    }

    #[test]
    fn a_run_of_many_files_costs_few_looks() {
        assert_eq!(looks(100, 100, 200), [2100]);
        // One while it goes on, and one when it is over.
        assert_eq!(looks(200, 40_000, 200), [30_000, 42_000]);
        // Single results of slow tests, and looks that take long.
        assert_eq!(looks(5_000, 60_000, 200).len(), 7);
        assert_eq!(looks(5_000, 60_000, 3_000), [2_000, 65_000]);
    }
}
