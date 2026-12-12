//! TypeScript's `Map<number, V>` and `Set<number>` over pids: insertion order, keys compared as
//! `SameValueZero` (`-0` is `0`, every `NaN` one key), as `ProcessTable` keys them.

use std::collections::HashMap;

use crate::table::key;

/// `Map<number, V>`.
#[derive(Debug, Clone, PartialEq)]
pub struct PidMap<V> {
    entries: Vec<(f64, V)>,
    index: HashMap<u64, usize>,
}

impl<V> Default for PidMap<V> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }
}

impl<V> PidMap<V> {
    pub fn new() -> Self {
        Self::default()
    }

    /// `map.set(pid, value)`: a pid set again keeps its place. The key is stored as `Map`
    /// stores it, `-0` as `0`.
    pub fn insert(&mut self, pid: f64, value: V) {
        match self.index.get(&key(pid)) {
            Some(&at) => self.entries[at].1 = value,
            None => {
                self.index.insert(key(pid), self.entries.len());
                self.entries
                    .push((if pid == 0.0 { 0.0 } else { pid }, value));
            }
        }
    }

    pub fn get(&self, pid: f64) -> Option<&V> {
        self.index.get(&key(pid)).map(|&at| &self.entries[at].1)
    }

    pub fn get_mut(&mut self, pid: f64) -> Option<&mut V> {
        self.index.get(&key(pid)).map(|&at| &mut self.entries[at].1)
    }

    pub fn contains(&self, pid: f64) -> bool {
        self.index.contains_key(&key(pid))
    }

    /// The entries in `Map` order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (f64, &V)> {
        self.entries.iter().map(|(pid, v)| (*pid, v))
    }

    pub fn keys(&self) -> impl ExactSizeIterator<Item = f64> + '_ {
        self.entries.iter().map(|(pid, _)| *pid)
    }

    pub fn values(&self) -> impl ExactSizeIterator<Item = &V> {
        self.entries.iter().map(|(_, v)| v)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<V> FromIterator<(f64, V)> for PidMap<V> {
    fn from_iter<I: IntoIterator<Item = (f64, V)>>(entries: I) -> Self {
        let mut map = PidMap::new();
        for (pid, v) in entries {
            map.insert(pid, v);
        }
        map
    }
}

/// `Set<number>`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PidSet(PidMap<()>);

impl PidSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// `set.add(pid)`; whether it was new.
    pub fn insert(&mut self, pid: f64) -> bool {
        let new = !self.0.contains(pid);
        self.0.insert(pid, ());
        new
    }

    pub fn contains(&self, pid: f64) -> bool {
        self.0.contains(pid)
    }

    /// `[...set]`.
    pub fn to_vec(&self) -> Vec<f64> {
        self.0.keys().collect()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl FromIterator<f64> for PidSet {
    fn from_iter<I: IntoIterator<Item = f64>>(pids: I) -> Self {
        let mut set = PidSet::new();
        for pid in pids {
            set.insert(pid);
        }
        set
    }
}

/// `(a, b) => a - b` as `Array.prototype.sort` uses it: a stable sort by the difference's sign,
/// `NaN` (equal) keeping the order. Pids from a source are never `NaN`.
pub fn sort_numeric(pids: &mut [f64]) {
    pids.sort_by(|a, b| {
        let d = a - b;
        if d < 0.0 {
            std::cmp::Ordering::Less
        } else if d > 0.0 {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });
}
