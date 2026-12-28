//! 032-1076. The background run gives way as soon as an accepted edit reaches
//! a test by the last publication, and not only when the next one is saved.
//! Beside a run whose tests write into the worktree that can take minutes: each
//! write is a change, and ends the listing. The scheduler decides
//! (`Scheduler::edit_comes`), and nothing is keyed, told or saved for it.
use super::*;
use crate::revision::Staged;
use squeal_scheduler::{Cancel, Kind, Lane, RunId};
use squeal_wire::runner::Change;

impl WorktreeEngine {
    /// Before the revision is accepted, while the last keys still stand. New
    /// bytes in a file that a test reads are an edit. A file that comes or goes
    /// is none here: the tests of the run itself make and remove such files. If
    /// it is a new test, its listing says so (`note_new_tests`), and what else
    /// it reaches is known at the next publication, as before. Nor are a runner's
    /// settings: all its tests run in the background for them, and would wait as
    /// after a cut.
    pub(super) fn note_edit(&mut self, revision: &Staged) {
        if !self.can_give_way() {
            return;
        }
        let Some(index) = &self.inventory.index else {
            return;
        };
        let changes = revision.changes().iter();
        let paths: HashSet<_> = changes.clone().map(|c| c.path).collect();
        if earlier::many(&paths, index) {
            return;
        }
        let edited = changes.filter(|c| c.old_hash.is_some() && c.new_hash.is_some());
        let names = edited.filter_map(|c| {
            let name = str::from_utf8(self.ledger.paths().resolve(c.path)?).ok()?;
            scan::bytes_alone(name).then_some(c.path)
        });
        let mut lanes = HashSet::new();
        for path in names {
            for file in index.readers_of(&self.ledger, path) {
                let Some(id) = self.inventory.id(&self.ledger, &file) else {
                    continue;
                };
                let owner = self.inventory.owner(id);
                if let Some(lane) = self.fast_lane(self.inventory.part(id), owner)
                    && !lanes.contains(&lane)
                    && let Some(key) = index.get(&self.ledger, &file)
                    && self.reads(key, &file, path)
                    && !self.keying.is_setting(&self.ledger, &file, index, path)
                {
                    lanes.insert(lane);
                }
            }
        }
        self.give_way(&lanes);
    }

    /// The listing under way names a test that came with an edit. No key was
    /// made of it yet, so `note_edit` could not know.
    pub(super) fn note_new_tests(&mut self) {
        let new = std::mem::take(&mut self.scan.new_tests);
        if new.is_empty() || !self.can_give_way() {
            return;
        }
        let lanes = new.into_iter().filter_map(|(part, file)| {
            let path = file.path.encode_utf16().collect::<Vec<_>>();
            let owner = self.config.facts.owner_of(&file.project, &path);
            self.fast_lane(part, owner)
        });
        self.give_way(&lanes.collect());
    }

    /// Where an edit's work starts by itself: no group of its own, no slot.
    fn fast_lane(&self, part: usize, owner: usize) -> Option<Lane> {
        let group = &self.config.facts.groups()[owner];
        let (lane, slot) = Spec::lane(&self.config.hosts, part);
        let alone = group.index.is_none() && group.name == "tests";
        (alone && slot.is_none()).then_some(Lane(lane as u32))
    }

    fn background(&self) -> impl Iterator<Item = RunId> + '_ {
        let open = |f: &&Flight| f.tier.kind == Kind::Backlog && f.cuttable();
        self.flights.iter().filter(open).map(|f| f.tier.id)
    }

    fn can_give_way(&self) -> bool {
        !self.held() && self.background().next().is_some()
    }

    fn give_way(&mut self, lanes: &HashSet<Lane>) {
        let runs: Vec<_> = self.background().collect();
        for run in runs {
            let now = self.now;
            if (lanes.iter()).any(|&lane| self.scheduler.edit_comes(now, run, lane)) {
                self.yields.push((run, Cancel::Backlog));
            }
        }
    }

    /// After a publication: what a background run has left to do can have turned
    /// up in the store since it began (`Scheduler::is_spent`).
    pub(super) fn end_spent_runs(&mut self) {
        let Some(index) = &self.inventory.index else {
            return;
        };
        let passed = |id| {
            let file = self.inventory.file(&self.ledger, id);
            let key = index.get(&self.ledger, &file);
            let hit = key.is_some_and(|key| self.hit(&self.inventory, id, &file, key));
            let known = self.outcomes.known(&self.ledger, &file);
            hit && known.is_some_and(|k| k.states.iter().all(|s| s.outcome != Outcome::Fail))
        };
        let spent = |&run: &RunId| self.scheduler.is_spent(run, passed);
        let runs: Vec<_> = self.background().filter(spent).collect();
        for run in runs {
            self.scheduler.end_spent(run);
            self.yields.push((run, Cancel::Spent));
        }
    }

    /// The next step sends the cuts, before it looks or lists again.
    pub(super) fn send_cuts(&mut self) -> io::Result<()> {
        for (run, reason) in std::mem::take(&mut self.yields) {
            self.yield_tier(run, reason)?;
        }
        Ok(())
    }
}

/// Those of a new list that a change since the last one has added.
pub(super) fn added(files: &[TestFileRef], changes: &[InvalidatedPath]) -> Vec<TestFileRef> {
    let added = changes.iter().filter(|c| c.kind == Change::Add);
    let added: HashSet<_> = added.map(|c| c.path.as_str()).collect();
    if added.is_empty() {
        return vec![];
    }
    let new = files.iter().filter(|f| added.contains(&*f.path));
    new.cloned().collect()
}
