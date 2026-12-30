//! Which edits the walks kept from an ended listing know already (032-1227).
//!
//! Every listing tells the runners each edit since the last complete one again.
//! A walk made after that is as true as one of a listing that goes on to its
//! end: only an edit that came later can end it. Without this, a new file or a
//! setting made every edit after it begin the long reading from nothing.
use super::*;

/// The edits since the last complete listing, numbered as they came.
#[derive(Default)]
pub(in crate::assembly) struct Arrivals {
    last: u64,
    of: HashMap<String, u64>,
}

impl Arrivals {
    pub fn note(&mut self, changes: &[InvalidatedPath]) {
        self.last += 1;
        let paths = changes.iter().map(|c| (c.path.clone(), self.last));
        self.of.extend(paths);
    }
    pub fn last(&self) -> u64 {
        self.last
    }
    /// A complete listing knows them all. The count goes on, for the walks.
    pub fn clear(&mut self) {
        self.of.clear();
    }
}

/// How many edits had come when the walks of a part were made.
#[derive(Default)]
pub(in crate::assembly) struct Age {
    at: u64,
    /// The edited paths that this scan tells of and the walks know.
    known: HashSet<String>,
    /// What `at` is when this scan has applied the others.
    next: u64,
}

impl Age {
    pub fn of(at: u64) -> Self {
        Self {
            at,
            ..Self::default()
        }
    }
    pub fn begin(&mut self, changes: &[InvalidatedPath], arrivals: &Arrivals, next: u64) {
        let number = |c: &InvalidatedPath| arrivals.of.get(&c.path).copied();
        let known = |c: &&InvalidatedPath| number(c).is_some_and(|n| n <= self.at);
        self.known = (changes.iter().filter(known))
            .map(|c| c.path.clone())
            .collect();
        self.next = next;
    }
    /// The edits that came after the walks. One without a number is one.
    pub fn newer(&self, changes: &[InvalidatedPath]) -> Vec<InvalidatedPath> {
        let newer = changes.iter().filter(|c| !self.known.contains(&c.path));
        newer.cloned().collect()
    }
    pub fn applied(&mut self) {
        self.at = self.at.max(self.next);
    }
    /// Walks of both ages are together from here on.
    pub fn joined(&self, at: u64) -> Self {
        Self::of(self.at.min(at))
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
        let mut age = Age::of(arrivals.last());
        let changes = [a.clone(), b.clone()];
        let newer = |age: &mut Age, arrivals: &Arrivals| -> Vec<_> {
            age.begin(&changes, arrivals, arrivals.last());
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
        assert_eq!(newer(&mut age.joined(1), &arrivals), ["a", "b"]);
        // After a complete listing nothing here has a number.
        arrivals.clear();
        assert_eq!(newer(&mut age, &arrivals), ["a", "b"]);
    }
}
