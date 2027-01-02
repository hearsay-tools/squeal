//! 032-560. An edit's own tests come before a long listing. While nothing of
//! this start is listed yet, the edited test files and the tests named after
//! an edited source are walked, keyed, published and run. Then the rest is
//! listed as if that had not been.
//!
//! 032-696. The same when a file that came or went, or a new configuration,
//! makes every walk of a long listing doubtful. The inventory before it stays
//! the measure of what moved, and the queue its files had waits beside it.
//!
//! The publication of such a first part is `Inventory::partial`. To every
//! reader outside the engine it is a listing that still goes on. What it left
//! out waits here for the whole publication.
mod aside;
mod lanes;
mod needed;
pub(super) use lanes::Lanes;

use super::*;
use crate::keying::FileKey;
use squeal_scheduler::Aside;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct First {
    /// An edit has come that no first part was looked for yet.
    due: bool,
    /// A cut took longer than the wait for it. Publishing the whole list
    /// clears the changes, but the edit still has its place (032-1110).
    after_cut: Option<Pick>,
    open: bool,
    /// A scan since `open` left tests out, so its lists are not whole.
    left_out: bool,
    changed: HashSet<PathId>,
    /// Those of `changed` that a first part was published for, and that did
    /// not change again.
    told: HashSet<PathId>,
    affected: HashSet<FileId>,
    /// The tests of first parts since the last whole inventory, with what each
    /// one read by its own walk there (032-1356).
    had: HashMap<FileId, Arc<[PathId]>>,
    /// How many edits in a row ended the run of one of these.
    dropped: HashMap<FileId, u8>,
    invalidations: Vec<InvalidatedPath>,
    /// The walks of what is left out, for the listing that follows.
    aside: scan::Cache,
    /// No inventory at all came before the first part.
    cold: bool,
    /// The whole inventory before the first part, until the next one.
    pub(super) before: Option<Inventory>,
    /// The scheduled work of the files that are in `before` only.
    pub(super) queue: Aside,
}

/// Which tests a scan is about, if not all.
#[derive(Clone)]
pub(super) struct Pick {
    paths: Arc<HashSet<String>>,
    /// The tests that named an edited file before, the likeliest first.
    read: Arc<[TestFileRef]>,
    /// The tests of runs that ended and are not judged yet. Only a listing that
    /// has them can judge them, so they come on top of `most`.
    ended: Arc<[TestFileRef]>,
    /// A part with no more tests than this is listed whole.
    over: usize,
    /// More tests than this are no first part.
    most: usize,
}
impl Pick {
    pub fn leaves_out(&self, listed: usize) -> bool {
        listed > self.over
    }
    fn covers(&self, c: &squeal_wire::runner::Closure) -> bool {
        let named = |p: &str| self.paths.contains(p);
        named(&c.test_file.path)
            || c.paths.iter().any(|p| named(p))
            || self.read.contains(&c.test_file)
            || self.ended.contains(&c.test_file)
    }
    /// The listed files that the edits name. Of a name that several tests have
    /// and none near the source, `covers` finds out which ones load it. They
    /// are left out where that is more to walk than a first part.
    pub fn of(&self, files: &[TestFileRef]) -> Vec<TestFileRef> {
        let tests: HashSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
        let names = edit::namesakes(&tests);
        let mut own = HashSet::new();
        let mut maybe = HashSet::new();
        for path in self.paths.iter() {
            match tests.get(path.as_str()) {
                Some(test) => _ = own.insert(*test),
                None => {
                    let (sure, all) = names(path);
                    if sure.is_empty() {
                        maybe.extend(all);
                    }
                    own.extend(sure);
                }
            }
        }
        let of = |names: &HashSet<&str>| -> Vec<_> {
            let files = files.iter().filter(|f| names.contains(f.path.as_str()));
            files.cloned().collect()
        };
        maybe.extend(&own);
        let picks = [of(&maybe), of(&own)];
        let Some(mut picked) = picks.into_iter().find(|p| p.len() <= self.most) else {
            return vec![];
        };
        let ended = self.ended.iter().filter(|f| files.contains(f));
        let ended: Vec<_> = ended.cloned().collect();
        picked.retain(|f| !ended.contains(f));
        // With the source's name first, as in `enqueue_edits` (032-761).
        let (named, others): (Vec<_>, Vec<_>) =
            (self.read.iter()).partition(|f| maybe.contains(f.path.as_str()));
        for file in named.into_iter().chain(others) {
            let had = picked.contains(file) || ended.contains(file);
            if picked.len() < self.most && !had && files.contains(file) {
                picked.push(file.clone());
            }
        }
        picked.extend(ended);
        picked
    }
}

impl First {
    pub fn note_edit(&mut self, changes: impl Iterator<Item = PathId>) {
        self.after_cut = None;
        self.due = true;
        for path in changes {
            self.told.remove(&path);
        }
    }
    /// Tests of earlier first parts that read one of these. What is published
    /// then can be a later part, which does not name them.
    pub fn reads(&self, change: PathId) -> impl Iterator<Item = FileId> {
        let had = self.had.iter().filter(move |(_, i)| i.contains(&change));
        had.map(|(id, _)| *id)
    }
    /// An edit comes. One of its tests that runs has to begin again, and if that
    /// happens each time, it takes longer than these edits leave.
    pub fn note_runs(&mut self, scheduler: &Scheduler, change: PathId) {
        for id in self.reads(change).collect::<Vec<_>>() {
            match scheduler.state(id) {
                Some((_, Phase::Running(_))) => {
                    let times = self.dropped.entry(id).or_default();
                    *times = times.saturating_add(1);
                }
                Some((_, Phase::Settled)) => _ = self.dropped.remove(&id),
                _ => (),
            }
        }
    }
    /// It waits for a run since an earlier first part, or has one that is open.
    fn is_open(&self, scheduler: &Scheduler) -> HashSet<FileId> {
        let here = self.had.keys().filter(|&&id| {
            let state = scheduler.state(id).map(|(_, phase)| phase);
            matches!(state, Some(Phase::Queued | Phase::Running(_)))
        });
        let aside = self.queue.owed().map(|w| &w.id);
        let aside = aside.filter(|id| self.had.contains_key(id));
        here.chain(aside).copied().collect()
    }
    /// The runners start anew before the first part has ended. The edit has not
    /// got its place yet (032-952).
    pub fn again(&mut self) {
        self.after_cut = None;
        self.due |= self.open;
    }
    /// The first part before this publication had this change too, so it is no
    /// new edit of a file that rests (032-585).
    pub fn told(&self, path: &PathId) -> bool {
        self.told.contains(path)
    }
    pub fn changed(&self) -> &HashSet<PathId> {
        &self.changed
    }
    /// The whole inventory is published.
    pub fn listed(&mut self) {
        self.told.clear();
        self.had.clear();
        self.dropped.clear();
    }
    /// A scan ends here, complete or not.
    pub fn keep(&mut self, scan: &mut Scan) {
        let aside = std::mem::take(&mut scan.aside);
        // What a later scan puts aside is the list of the first part itself.
        if !self.left_out {
            self.aside.extend(aside);
        }
        self.left_out |= scan.left_out;
    }
    pub fn aside(&mut self) -> &mut scan::Cache {
        &mut self.aside
    }
    pub fn is_cold(&self) -> bool {
        self.cold
    }
    /// What was last known of this file, whichever inventory held it.
    pub fn known<'a>(
        &'a self,
        now: &'a Inventory,
        ledger: &Ledger,
        file: &TestFileRef,
    ) -> Option<&'a FileKey> {
        let mut last = [Some(now), self.before.as_ref()].into_iter().flatten();
        last.find_map(|i| i.index.as_ref()?.get(ledger, file))
    }
    /// Somebody asked for a run of this file, which waits beside a first part.
    pub fn asked(&self, ledger: &Ledger, file: &TestFileRef) -> bool {
        let id = self.before.as_ref().and_then(|i| i.id(ledger, file));
        id.is_some_and(|id| self.queue.asked(id))
    }
    pub fn selection<'a>(&'a self, now: &'a Inventory, project: &str) -> Option<&'a Arc<str>> {
        let before = || self.before.as_ref()?.selection(project);
        now.selection(project).or_else(before)
    }
}

impl WorktreeEngine {
    /// The published or pending inventory is a first part. Its files are
    /// listed, and nothing is known of any other.
    pub fn partial_inventory(&self) -> bool {
        self.publishing.as_ref().unwrap_or(&self.inventory).partial
    }

    /// After `begin_scan`: whether that scan is about an edit's own tests.
    pub(super) fn begin_first(&mut self) {
        self.pick_first();
        if self.first.left_out && self.scan.pick.is_none() {
            // An edit may have interrupted a first part and made another
            // impossible (e.g. more tests than a tier). Its cached lists are
            // subsets. Restore the edits, but ask for the whole lists anew.
            self.restore_first();
            self.scan.cache.clear();
        }
    }

    fn pick_first(&mut self) {
        let due = std::mem::take(&mut self.first.due);
        let waiting = self.first.after_cut.take();
        let unlisted =
            self.inventory.index.is_none() || self.inventory.partial || self.remote.lookup.baseline;
        if !(due || self.first.open) || self.kit.is_some() || self.reg.commit_tree {
            return;
        }
        if !unlisted && !self.may_go_first() {
            // The end of the run begins the listing anew. The edit gets its place
            // then, if nothing was published meanwhile (032-1384).
            self.first.due = due && self.flights.iter().any(Flight::active);
            return;
        }
        // Changes that the start found are an edit too, but not beside a new one.
        // A checkout is none while a listing of before it stands (032-734).
        let whole = self.last_whole();
        let late = whole.and_then(|i| self.moves.late(i.index.as_ref()?));
        let late = late.unwrap_or_default();
        let all = || {
            let all = self.changed.iter().chain(&self.first.changed);
            all.filter(|p| !late.contains(p))
        };
        let new = all().any(|p| !self.earlier.contains(p));
        let paths = all().filter(|p| !new || !self.earlier.contains(p));
        let paths: HashSet<_> = paths
            .filter_map(|&p| str::from_utf8(self.ledger.paths().resolve(p)?).ok())
            .map(str::to_owned)
            .collect();
        let pick = if paths.is_empty() {
            // Names only. The queue came from the whole publication; the
            // listing after the cut must still find, walk and key the files.
            let Some(pick) = waiting else { return };
            if unlisted
                || self.stopping
                || self.flights.is_empty()
                // Unlike a new edit this replay must not take the place of
                // a wait, including one queued before the edit (032-1110 B1).
                || self.scheduler.has_request()
                || !self.remote.owed.is_empty()
                || !self.scheduler.edit_is_due(self.now)
            {
                return;
            }
            pick
        } else {
            Pick {
                paths: Arc::new(paths),
                read: self.read_before(&late).into(),
                ended: self.ended_before().into(),
                over: self.reg.whole_listing,
                most: self.config.policy["tierSize"].as_i64().unwrap_or(1) as usize,
            }
        };
        if !unlisted {
            if !self.is_worth(&pick) {
                return;
            }
            if !self.set_cut_runs_aside(due) {
                self.first.after_cut = Some(pick);
                return;
            }
        }
        if due && self.first.left_out {
            // These lists hold only what the earlier edits named.
            self.scan.cache.clear();
        }
        self.first.open = true;
        self.scan.left_out = self.first.left_out;
        self.scan.pick = Some(pick);
    }

    /// How many tests the edits reach by the last whole inventory, that are not
    /// listed since. Without those that run only when somebody asks, or at a stop.
    pub(super) fn reached(&self) -> usize {
        let Some(whole) = self.last_whole() else {
            return 0;
        };
        let groups = self.config.facts.groups();
        let held = |at: &str| matches!(at, "commit" | "manual" | "stop");
        let waits = |id: &FileId| {
            let group = groups.get(whole.owner(*id));
            group.is_some_and(|g| g.index.is_some() && g.at.as_str().is_some_and(held))
        };
        let ids: HashSet<_> = self.affected.iter().chain(&self.first.affected).collect();
        ids.into_iter()
            .filter(|id| whole.contains(**id) && !waits(id))
            .count()
    }

    fn last_whole(&self) -> Option<&Inventory> {
        let last = self.first.before.as_ref().unwrap_or(&self.inventory);
        (!last.partial).then_some(last)
    }

    /// The tests that named an edited file in the last whole inventory. Their
    /// walks are asked for again like all others: this is an order, no answer.
    fn read_before(&self, late: &HashSet<PathId>) -> Vec<TestFileRef> {
        let Some((whole, index)) = self.last_whole().and_then(|i| Some((i, i.index.as_ref()?)))
        else {
            return vec![];
        };
        let changed = |p: &PathId| {
            (self.changed.contains(p) || self.first.changed.contains(p)) && !late.contains(p)
        };
        let open = self.first.is_open(&self.scheduler);
        let ids = self.affected.iter().chain(&self.first.affected);
        let ids: HashSet<_> = ids.chain(&open).copied().collect();
        let mut read: Vec<_> = ids
            .into_iter()
            .filter(|&id| whole.contains(id))
            .filter_map(|id| {
                let file = whole.file(&self.ledger, id);
                let key = index.get(&self.ledger, &file)?;
                let own = self.ledger.paths().lookup(file.path.as_bytes())?;
                // Settings are an input of every test, and say nothing of any.
                let hops = key.imports.as_deref()?.iter();
                let mut hops = hops
                    .filter(|i| i.static_paths.iter().chain(&i.dynamic).any(changed))
                    .peekable();
                hops.peek()?;
                let direct = hops.any(|i| i.path == own);
                let known = self.outcomes.known(&self.ledger, &file);
                let ms = known.and_then(plan::duration);
                let ms = ms.or_else(|| self.times.get(id)).unwrap_or(u64::MAX);
                // Its turn has come, and no edit since then is one of its files.
                // The end of another run must not give its place away (032-1356).
                let moved = || key.inputs.iter().any(|p| self.changed.contains(p));
                let turn = open.contains(&id) && !moved();
                let late = self.first.dropped.get(&id).is_some_and(|n| *n > 1);
                Some(((late, !turn, !direct, ms), file))
            })
            .collect();
        read.sort_by(|a, b| {
            let path = |f: &TestFileRef| (f.path.clone(), f.project.clone());
            a.0.cmp(&b.0).then_with(|| path(&a.1).cmp(&path(&b.1)))
        });
        read.into_iter().map(|(_, file)| file).collect()
    }

    /// What ran since an earlier first part and ended well, if no edit since then
    /// is one of its files (032-1356).
    fn ended_before(&self) -> Vec<TestFileRef> {
        let ended = self.ended().filter(|f| f.ended_well());
        let files = ended.flat_map(|f| f.tier.files.iter().zip(&f.files));
        let still = files.filter(|(id, _)| {
            let inputs = self.first.had.get(id);
            inputs.is_some_and(|i| !i.iter().any(|p| self.changed.contains(p)))
        });
        still.map(|(_, file)| file.clone()).collect()
    }

    /// All parts have answered. False: no first part, so list everything.
    pub(super) fn scanned_first(&mut self) -> bool {
        if !self.scan.left_out {
            self.restore_first();
            return true;
        }
        let pick = self.scan.pick.as_ref().unwrap();
        self.scan.closures.retain(|c| pick.covers(c));
        if self.scan.closures.is_empty() || self.scan.closures.len() > pick.most + pick.ended.len()
        {
            self.close_first();
            return false;
        }
        for f in self.flights.iter_mut().filter(|f| f.aside) {
            f.covered = false;
        }
        self.first.keep(&mut self.scan);
        // The next listing tells the hosts again and asks what is affected.
        let told = std::mem::take(&mut self.invalidations);
        self.first.invalidations.extend(told);
        true
    }

    /// What `publish` must not take as done with the first part.
    pub(super) fn hold_first(&mut self, next: &Inventory) {
        if !self.inventory.partial {
            self.first.cold = self.inventory.index.is_none();
        }
        self.first.told.extend(&self.changed);
        self.first.changed.extend(self.changed.drain());
        let affected = std::mem::take(&mut self.affected).into_iter();
        let left = affected.filter(|&id| !next.contains(id));
        self.first.affected.extend(left);
        self.reschedule.retain(|&id, _| !next.contains(id));
        let Some(index) = &next.index else { return };
        for (id, file) in next.files(&self.ledger) {
            if let Some(key) = index.get(&self.ledger, &file) {
                self.first.had.insert(id, key.inputs.clone());
            }
        }
    }

    /// The first part has run, or cannot. List everything.
    pub(super) fn close_first(&mut self) {
        if self.first.open {
            self.cache = self.restore_first();
            self.scan = Scan::default();
            self.state = State::Dirty;
        }
    }
    pub(super) fn restore_first(&mut self) -> scan::Cache {
        self.first.keep(&mut self.scan);
        let first = &mut self.first;
        self.changed.extend(first.changed.drain());
        self.affected.extend(first.affected.drain());
        let mut told = std::mem::take(&mut first.invalidations);
        told.append(&mut self.invalidations);
        self.invalidations = told;
        first.open = false;
        first.left_out = false;
        std::mem::take(&mut first.aside)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_that_names_more_tests_than_a_tier_picks_none() {
        let names = (0..5).map(|n| format!("t{n}.test.ts"));
        let names = names.chain(["a/t5.test.ts".into(), "b/t5.test.ts".into()]);
        let files: Vec<_> = names.map(|p| TestFileRef::new("app", p)).collect();
        let part = |paths: &[&str], read: &[TestFileRef], ended: &[TestFileRef]| {
            let paths = paths.iter().map(|p| p.to_string()).collect();
            Pick {
                paths: Arc::new(paths),
                read: read.into(),
                ended: ended.into(),
                over: 3,
                most: 2,
            }
            .of(&files)
        };
        let pick = |paths: &[&str], read: &[TestFileRef]| part(paths, read, &[]);
        let of = |paths: &[&str]| pick(paths, &[]).len();
        assert_eq!(of(&["t1.ts", "t1.test.ts", "t4.test.ts"]), 2);
        assert_eq!(of(&["t1.ts", "t2.ts", "t4.test.ts"]), 0);
        // Two folders have a test of this name, and none is near its source.
        assert_eq!(of(&["src/t5.ts"]), 2);
        assert_eq!(of(&["src/t5.ts", "t1.ts"]), 1);
        // One of them loaded the source before, so it goes before other readers.
        let read = [files[2].clone(), files[6].clone()];
        let both = pick(&["src/t5.ts", "t1.ts"], &read);
        assert_eq!(both, [files[1].clone(), files[6].clone()]);
        // What ended stays in the part, and takes no place of the next ones.
        let next = part(&["t1.ts"], &files[2..5], &files[1..3]);
        assert_eq!(next, [3, 4, 1, 2].map(|n| files[n].clone()));
    }
}
