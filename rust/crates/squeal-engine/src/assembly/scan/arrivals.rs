//! Which edits the walks kept from an ended listing know already (032-1227).
//!
//! Every listing tells the runners each edit since the last complete one again.
//! A walk made after that is as true as one of a listing that goes on to its
//! end: only an edit that came later can end it. Without this, a new file or a
//! setting made every edit after it begin the long reading from nothing.
use super::cache::incremental;
use super::*;
use crate::assembly::shared_walks::now;

/// When a walk was made: after so many edits, and at this time of the clock.
#[derive(Default, Clone, Copy)]
pub(in crate::assembly) struct Moment {
    edits: u64,
    pub time: i128,
}

/// The edits since the last complete listing, numbered as they came.
#[derive(Default)]
pub(in crate::assembly) struct Arrivals {
    last: u64,
    of: HashMap<String, u64>,
    /// When new bytes were told of a file. Its own time is no news then, also
    /// after the listing that knew the edit.
    bytes: HashMap<String, i128>,
}

impl Arrivals {
    pub fn note(&mut self, changes: &[InvalidatedPath]) {
        self.last += 1;
        let paths = changes.iter().map(|c| (c.path.clone(), self.last));
        self.of.extend(paths);
        let (at, bytes) = (now(), changes.iter().filter(|c| incremental(c)));
        self.bytes.extend(bytes.map(|c| (c.path.clone(), at)));
    }
    /// For the walks of a scan that begins now. One that does not tell all edits
    /// again knows none.
    pub fn moment(&self, tells_all: bool) -> Moment {
        Moment {
            edits: if tells_all { self.last } else { 0 },
            time: now(),
        }
    }
    /// The files whose newer time these edits explain.
    pub fn explained(&self, changes: &[InvalidatedPath]) -> HashSet<String> {
        let told = changes.iter().map(|c| &c.path);
        told.chain(self.bytes.keys()).cloned().collect()
    }
    /// No walk is as old as these edits.
    pub fn forget_before(&mut self, time: i128) {
        self.bytes.retain(|_, at| *at >= time);
    }
    /// A complete listing knows them all. The count goes on, for the walks.
    pub fn clear(&mut self) {
        self.of.clear();
    }
}

/// When the oldest walks of a part were made.
#[derive(Default)]
pub(in crate::assembly) struct Age {
    at: Moment,
    /// The edited paths that this scan tells of and the walks know.
    known: HashSet<String>,
    /// How many the walks know when this scan has applied the others.
    next: u64,
}

impl Age {
    pub fn of(at: Moment) -> Self {
        Self {
            at,
            ..Self::default()
        }
    }
    pub fn begin(&mut self, changes: &[InvalidatedPath], arrivals: &Arrivals, next: Moment) {
        let number = |c: &InvalidatedPath| arrivals.of.get(&c.path).copied();
        let known = |c: &&InvalidatedPath| number(c).is_some_and(|n| n <= self.at.edits);
        self.known = (changes.iter().filter(known))
            .map(|c| c.path.clone())
            .collect();
        self.next = next.edits;
    }
    /// The edits that came after the walks. One without a number is one.
    pub fn newer(&self, changes: &[InvalidatedPath]) -> Vec<InvalidatedPath> {
        let newer = changes.iter().filter(|c| !self.known.contains(&c.path));
        newer.cloned().collect()
    }
    pub fn applied(&mut self) {
        self.at.edits = self.at.edits.max(self.next);
    }
    pub fn time(&self) -> i128 {
        self.at.time
    }
    /// What the disk had at this time ended none of the walks that are left.
    pub fn stands_at(&mut self, now: Moment) {
        self.at.time = now.time;
    }
    /// Walks of both ages are together from here on.
    pub fn joined(&self, at: Moment) -> Self {
        Self::of(Moment {
            edits: self.at.edits.min(at.edits),
            time: self.at.time.min(at.time),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_wire::runner::Change;

    #[test]
    fn a_walk_knows_only_the_edits_before_it() {
        let edit = |path: &str| InvalidatedPath {
            path: path.into(),
            kind: Change::Change,
        };
        let (a, b) = (edit("a"), edit("b"));
        let mut arrivals = Arrivals::default();
        arrivals.note(std::slice::from_ref(&a));
        let mut age = Age::of(arrivals.moment(true));
        let changes = [a.clone(), b.clone()];
        let newer = |age: &mut Age, arrivals: &Arrivals| -> Vec<_> {
            age.begin(&changes, arrivals, arrivals.moment(true));
            let newer = age.newer(&changes).into_iter();
            newer.map(|c| c.path).collect()
        };
        // The other has no number yet.
        assert_eq!(newer(&mut age, &arrivals), ["b"]);
        arrivals.note(&[b]);
        assert_eq!(newer(&mut age, &arrivals), ["b"]);
        // A scan that ended before it applied that does not count.
        assert_eq!(newer(&mut age, &arrivals), ["b"]);
        age.applied();
        assert!(newer(&mut age, &arrivals).is_empty());
        // The same file once more.
        arrivals.note(&[a]);
        assert_eq!(newer(&mut age, &arrivals), ["a"]);
        age.applied();
        // Beside older walks, all count as old.
        let older = Moment { edits: 1, time: 0 };
        assert_eq!(newer(&mut age.joined(older), &arrivals), ["a", "b"]);
        // After a complete listing nothing here has a number.
        arrivals.clear();
        assert_eq!(newer(&mut age, &arrivals), ["a", "b"]);
    }
}
