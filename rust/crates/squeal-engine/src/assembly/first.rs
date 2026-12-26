//! 032-560. An edit's own tests come before a long listing. While nothing of
//! this start is listed yet, the edited test files and the tests named after
//! an edited source are walked, keyed, published and run. Then the rest is
//! listed as if that had not been.
//!
//! The publication of such a first part is `Inventory::partial`. To every
//! reader outside the engine it is a listing that still goes on. What it left
//! out waits here for the whole publication.
mod lanes;
pub(super) use lanes::Lanes;

use super::*;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct First {
    /// An edit has come that no first part was looked for yet.
    due: bool,
    open: bool,
    /// A scan since `open` left tests out, so its lists are not whole.
    left_out: bool,
    changed: HashSet<PathId>,
    /// Those of `changed` that a first part was published for, and that did
    /// not change again.
    told: HashSet<PathId>,
    affected: HashSet<FileId>,
    invalidations: Vec<InvalidatedPath>,
    /// The walks of what is left out, for the listing that follows.
    aside: scan::Cache,
    /// No inventory at all came before the first part.
    cold: bool,
}

/// Which tests a scan is about, if not all.
#[derive(Clone)]
pub(super) struct Pick {
    paths: Arc<HashSet<String>>,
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
        let named = |p: &String| self.paths.contains(p);
        named(&c.test_file.path) || c.paths.iter().any(named)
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
        let small = picks.into_iter().find(|p| p.len() <= self.most);
        small.unwrap_or_default()
    }
}

impl First {
    pub fn note_edit(&mut self, changes: impl Iterator<Item = PathId>) {
        self.due = true;
        for path in changes {
            self.told.remove(&path);
        }
    }
    /// The first part before this publication had this change too, so it is no
    /// new edit of a file that rests (032-585).
    pub fn told(&self, path: &PathId) -> bool {
        self.told.contains(path)
    }
    /// The whole inventory is published.
    pub fn listed(&mut self) {
        self.told.clear();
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
}

impl WorktreeEngine {
    /// The published or pending inventory is a first part. Its files are
    /// listed, and nothing is known of any other.
    pub fn partial_inventory(&self) -> bool {
        self.publishing.as_ref().unwrap_or(&self.inventory).partial
    }

    /// After `begin_scan`: whether that scan is about an edit's own tests.
    pub(super) fn begin_first(&mut self) {
        let due = std::mem::take(&mut self.first.due);
        let unlisted =
            self.inventory.index.is_none() || self.inventory.partial || self.remote.lookup.baseline;
        if !unlisted || !(due || self.first.open) || self.kit.is_some() || self.reg.commit_tree {
            return;
        }
        // Changes that the start found are an edit too, but not beside a new one.
        let all = || self.changed.iter().chain(&self.first.changed);
        let new = all().any(|p| !self.earlier.contains(p));
        let paths = all().filter(|p| !new || !self.earlier.contains(p));
        let paths: HashSet<_> = paths
            .filter_map(|&p| str::from_utf8(self.ledger.paths().resolve(p)?).ok())
            .map(str::to_owned)
            .collect();
        if paths.is_empty() {
            return;
        }
        if due && self.first.left_out {
            // These lists hold only what the earlier edits named.
            self.scan.cache.clear();
        }
        self.first.open = true;
        self.scan.left_out = self.first.left_out;
        self.scan.pick = Some(Pick {
            paths: Arc::new(paths),
            over: self.reg.whole_listing,
            most: self.config.policy["tierSize"].as_i64().unwrap_or(1) as usize,
        });
    }

    /// All parts have answered. False: no first part, so list everything.
    pub(super) fn scanned_first(&mut self) -> bool {
        if !self.scan.left_out {
            self.restore_first();
            return true;
        }
        let pick = self.scan.pick.as_ref().unwrap();
        self.scan.closures.retain(|c| pick.covers(c));
        if self.scan.closures.is_empty() || self.scan.closures.len() > pick.most {
            self.close_first();
            return false;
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
        let of = |paths: &[&str]| {
            let paths = paths.iter().map(|p| p.to_string()).collect();
            Pick {
                paths: Arc::new(paths),
                over: 3,
                most: 2,
            }
            .of(&files)
            .len()
        };
        assert_eq!(of(&["t1.ts", "t1.test.ts", "t4.test.ts"]), 2);
        assert_eq!(of(&["t1.ts", "t2.ts", "t4.test.ts"]), 0);
        // Two folders have a test of this name, and none is near its source.
        assert_eq!(of(&["src/t5.ts"]), 2);
        assert_eq!(of(&["src/t5.ts", "t1.ts"]), 1);
    }
}
