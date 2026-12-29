//! Spec 001 D6 (001-171, here 032-904): a new failure is told at once, and its
//! file runs once more by itself. The store decides what is new, in the
//! transaction that saves the run, and remembers it over a restart
//! (`reruns:<worktree>`). Here the file is only queued again.
use super::*;
use crate::outcomes::Outcome;

/// What the store must know of the run of one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked {
    /// Somebody asked for this very run, or it was the second look itself.
    pub forced: bool,
    /// In a named group, whose runs can take long.
    pub grouped: bool,
}

impl WorktreeEngine {
    /// Of the pending run, one for each file of its batch.
    pub fn pending_asks(&self) -> Vec<Asked> {
        let (Some(batch), Some(f)) = (self.outcomes.pending(), self.flights.first()) else {
            return vec![];
        };
        let of = |id: &FileId| self.scheduler.selected(f.tier.id, *id);
        let asks = f.tier.files.iter().map(|id| Asked {
            forced: of(id).is_none_or(|w| w.forced),
            // TS `isSlow`: any named group but `tests`.
            grouped: of(id).is_none_or(|w| {
                let group = w
                    .group
                    .and_then(|g| self.config.facts.groups().get(g as usize));
                group.is_some_and(|g| g.name != "tests")
            }),
        });
        asks.take(batch.files.len()).collect()
    }

    /// The files whose new failure the store has just saved, or saved before a
    /// restart, by the key they failed at.
    pub fn owe_second_looks(&mut self, files: Vec<(TestFileRef, String)>) {
        self.second.extend(files);
    }

    /// Owed and not queued yet.
    pub(super) fn owes_second_look(&self, project: &str, path: &str, key: &str) -> bool {
        let mut owed = self.second.iter();
        owed.any(|(f, k)| f.project == project && f.path == path && k == key)
    }

    /// Whether an open run is more than second looks. These leave every
    /// publication as it is up to their own result.
    pub fn runs_first_looks(&self) -> bool {
        self.flights.iter().any(|f| {
            let mut files = f.tier.files.iter();
            !files.all(|id| (self.scheduler.selected(f.tier.id, *id)).is_some_and(|w| w.second))
        })
    }

    /// The edit already withdrew this selection. Only a sole container run
    /// cut by that edit can retire before the new listing (032-1065). Check
    /// the IDs that finish_after will use, not just the cancellation reason.
    pub(super) fn barred_repeat(&self) -> bool {
        let [f] = self.flights.as_slice() else {
            return false;
        };
        self.state == State::Dirty
            && f.overtaken
            && f.cutting()
            && !f.bar_all
            && !f.aside
            && f.owned.is_none()
            && f.env.is_empty()
            && self.pending().is_none()
            && !self.restart
            && !self.inventory.partial
            && !self.tentative_inventory()
            && self.config.hosts.len() == 1
            && matches!(self.hosts.get(f.part), Some(Host::Container(_)))
            && !self.runs_first_looks()
            && !f.files.is_empty()
            && f.files.len() == f.tier.files.len()
            && f.files.iter().zip(&f.tier.files).all(|(file, id)| {
                f.barred.contains(id) && self.inventory.id(&self.ledger, file) == Some(*id)
            })
    }

    /// Another scheduler takes over, or no runner lists these files now: the
    /// scheduler forgets their runs.
    pub(super) fn keep_second_looks(&mut self, gone: impl Fn(FileId) -> bool) {
        let open = self.scheduler.unfinished().filter(|(w, _)| gone(w.id));
        let looks = open.filter(|(w, _)| w.second && self.inventory.contains(w.id));
        let kept: Vec<_> = looks
            .map(|(w, _)| (self.inventory.file(&self.ledger, w.id), w.key.clone()))
            .collect();
        self.second.extend(kept);
    }

    /// Whether `file` failed at `key` and nothing has happened to it since.
    pub(super) fn second_look_due(&self, index: &Index, file: &TestFileRef, key: &str) -> bool {
        let now = index.get(&self.ledger, file);
        now.is_some_and(|now| now.key == key) && self.fails_at(file, key)
    }
    fn fails_at(&self, file: &TestFileRef, key: &str) -> bool {
        self.outcomes.known(&self.ledger, file).is_some_and(|k| {
            k.key.as_deref() == Some(key) && k.states.iter().any(|s| s.outcome == Outcome::Fail)
        })
    }

    /// With a whole listing at hand. A file whose key moved meanwhile runs at
    /// its new key like any other, and has no second look at the old one. One
    /// whose runner cannot list it now stays owed (032-985).
    pub(super) fn look_again_at_failures(&mut self) {
        if self.second.is_empty()
            || self.inventory.index.is_none()
            || !self.published()
            || self.tentative_inventory()
        {
            return;
        }
        for (file, key) in std::mem::take(&mut self.second) {
            let index = self.inventory.index.as_ref().unwrap();
            let Some(id) = self.inventory.id(&self.ledger, &file) else {
                if self.fails_at(&file, &key) {
                    self.second.push((file, key));
                }
                continue;
            };
            let settled = matches!(
                self.scheduler.state(id),
                Some((w, Phase::Settled)) if w.key == key
            );
            if !settled || !self.second_look_due(index, &file, &key) {
                continue;
            }
            // Its failure at this key has paid what the engine before left. No
            // claim marks the second look, so a publication that took it for
            // the owed run would leave the row `queued` for good (032-1041).
            if matches!(self.owed.get(&file), Some(owed::Debt::Queued(k)) if *k == key) {
                self.owed.remove(&file);
            }
            let mut work = self.work(&self.inventory, id, &file);
            (work.forced, work.second) = (true, true);
            self.scheduler.enqueue(self.now, work, Origin::Backlog);
            self.planner_wake = None;
        }
    }
}
