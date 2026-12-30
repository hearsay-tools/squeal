//! 032-1076, 1110. The background run gives way when an edit reaches a test
//! by the last publication. A hint can ask even before the first disk pass.
//! Beside a run whose tests write into the worktree that can take minutes: each
//! write is a change, and ends the listing. The scheduler decides
//! (`Scheduler::edit_comes`), and nothing is keyed, told or saved for it.
use super::*;
use crate::revision::{Content, Staged, hint_blob};
use squeal_scheduler::{Cancel, Kind, Lane, RunId};
use squeal_wire::runner::Change;

impl WorktreeEngine {
    /// Only changed bytes of a test or direct import justify spending a cut.
    /// A touch or a test rewriting the same bytes must leave it for the next
    /// edit. On doubt wait for the full observation, which always runs and
    /// alone can supply a revision or a result to the writer.
    pub(super) fn cut_on_hint(&mut self, batch: &squeal_watch::Batch) -> io::Result<()> {
        let [path] = batch.paths.as_slice() else {
            return Ok(());
        };
        if batch.lost.is_none()
            && self.can_give_way()
            && let Some(index) = &self.inventory.index
            && index.fresh(&self.ledger)
            && let Some(name) = path.to_str().filter(|s| scan::bytes_alone(s))
            && let Some(id) = self.ledger.paths().lookup(name.as_bytes())
            && let Content::Present(old) = self.ledger.hash(id)
        {
            let lanes = self.edit_lanes(index, std::iter::once(id), true);
            if lanes.is_empty()
                || !hint_blob(self.reg.env.root(), self.listing.format(), name.as_bytes())
                    .is_ok_and(|hash| hash.is_some_and(|new| new != old))
            {
                return Ok(());
            }
            self.give_way(&lanes);
            self.send_cuts()?;
        }
        Ok(())
    }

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
        let lanes = self.edit_lanes(index, names, false);
        self.give_way(&lanes);
    }

    fn edit_lanes(
        &self,
        index: &Index,
        names: impl Iterator<Item = PathId>,
        hint: bool,
    ) -> HashSet<Lane> {
        let mut lanes = HashSet::new();
        for path in names {
            for file in index.readers_of(&self.ledger, path) {
                let Some(id) = self.inventory.id(&self.ledger, &file) else {
                    continue;
                };
                // A background run may have rebuilt its own import. The
                // writer still checks the reply before any result counts.
                if self
                    .generated
                    .get(&file)
                    .is_some_and(|paths| paths.contains(&path))
                    && self.flights.iter().any(|f| {
                        f.tier.kind == Kind::Backlog
                            && !f.routed
                            && f.cuttable()
                            && f.tier.files.contains(&id)
                    })
                {
                    continue;
                }
                let owner = self.inventory.owner(id);
                if let Some(lane) = self.fast_lane(self.inventory.part(id), owner)
                    && !lanes.contains(&lane)
                    && let Some(key) = index.get(&self.ledger, &file)
                    && (self.imports_directly(key, &file, path)
                        || if hint {
                            self.ledger.paths().lookup(file.path.as_bytes()) == Some(path)
                        } else {
                            self.reads(key, &file, path)
                        })
                    && !self.keying.is_setting(&self.ledger, &file, index, path)
                {
                    lanes.insert(lane);
                }
            }
        }
        lanes
    }

    /// Before its first result, a declared input has no observed read. The
    /// test's own static import still proves enough to give way, not to
    /// accept a result. A declaration on its own says nothing here.
    fn imports_directly(
        &self,
        key: &crate::keying::FileKey,
        file: &TestFileRef,
        path: PathId,
    ) -> bool {
        let Some(test) = self.ledger.paths().lookup(file.path.as_bytes()) else {
            return false;
        };
        key.imports.as_deref().is_some_and(|rows| {
            rows.iter()
                .any(|row| row.path == test && row.static_paths.contains(&path))
        })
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
                self.yields.push(run);
            }
        }
    }

    /// The next step sends the cuts, before it looks or lists again.
    pub(super) fn send_cuts(&mut self) -> io::Result<()> {
        for run in std::mem::take(&mut self.yields) {
            self.yield_tier(run, Cancel::Backlog)?;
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
