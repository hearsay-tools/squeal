//! The folders that have a watch, by its number and by name (032-1401). A test
//! makes and deletes folders all the time, and each of them asks what was known
//! below it. In the order of names that is the next ones, not all of them.
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Included, Unbounded};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Names {
    /// Hard links share a watch.
    of: BTreeMap<u32, Vec<Arc<Path>>>,
    by_name: BTreeSet<(Arc<Path>, u32)>,
    /// Watches whose last name went. They are still to be taken back.
    bare: BTreeSet<u32>,
}

impl Names {
    /// False: this watch has the name already.
    pub fn add(&mut self, wd: u32, name: &Path) -> bool {
        let name: Arc<Path> = name.into();
        let new = self.by_name.insert((name.clone(), wd));
        if new {
            self.of.entry(wd).or_default().push(name);
            self.bare.remove(&wd);
        }
        new
    }

    pub fn get(&self, wd: u32) -> &[Arc<Path>] {
        self.of.get(&wd).map_or(&[], Vec::as_slice)
    }

    /// The kernel took this watch back.
    pub fn remove(&mut self, wd: u32) {
        for name in self.of.remove(&wd).into_iter().flatten() {
            self.by_name.remove(&(name, wd));
        }
        self.bare.remove(&wd);
    }

    /// The watches with this name. A folder that another one replaced keeps its
    /// own until its end is told.
    pub fn watches(&self, name: &Path) -> impl Iterator<Item = u32> {
        let of = self.by_name.range((Arc::from(name), 0)..);
        let name = name.to_owned();
        of.take_while(move |(n, _)| **n == *name).map(|(_, wd)| *wd)
    }

    /// This name alone, whatever watch has it.
    pub fn forget(&mut self, name: &Path) {
        for wd in self.watches(name).collect::<Vec<_>>() {
            self.take((name.into(), wd));
        }
    }

    /// `top` and all below it.
    pub fn forget_below(&mut self, top: &Path) {
        let all = self.by_name.range((Arc::from(top), 0)..);
        let all: Vec<_> = all
            .take_while(|(name, _)| name.starts_with(top))
            .cloned()
            .collect();
        all.into_iter().for_each(|one| self.take(one));
    }

    fn take(&mut self, one: (Arc<Path>, u32)) {
        self.by_name.remove(&one);
        let (name, wd) = one;
        if let Some(names) = self.of.get_mut(&wd) {
            names.retain(|n| *n != name);
            if names.is_empty() {
                self.bare.insert(wd);
            }
        }
    }

    /// One watch without a name, which is forgotten here.
    pub fn take_bare(&mut self) -> Option<u32> {
        let wd = self.bare.pop_first()?;
        self.of.remove(&wd);
        Some(wd)
    }

    #[cfg(test)]
    pub fn iter(&self) -> impl Iterator<Item = (u32, &[Arc<Path>])> {
        self.of.iter().map(|(wd, names)| (*wd, names.as_slice()))
    }
}

/// A sorted set or map of names that can lose `top` and all below it.
pub(super) trait Below {
    fn forget_below(&mut self, top: &Path);
}

fn is_below<'a>(mut from: impl Iterator<Item = &'a PathBuf>, top: &Path) -> Option<PathBuf> {
    from.next().filter(|name| name.starts_with(top)).cloned()
}

impl Below for BTreeSet<PathBuf> {
    fn forget_below(&mut self, top: &Path) {
        while let Some(name) = is_below(self.range::<Path, _>((Included(top), Unbounded)), top) {
            self.remove(&name);
        }
    }
}

impl<T> Below for BTreeMap<PathBuf, T> {
    fn forget_below(&mut self, top: &Path) {
        let next = |all: &Self| {
            let from = all.range::<Path, _>((Included(top), Unbounded));
            is_below(from.map(|(name, _)| name), top)
        };
        while let Some(name) = next(self) {
            self.remove(&name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As it was done before: every name is asked for all that is above it.
    fn stays(name: &Path, changed: &BTreeSet<PathBuf>) -> bool {
        !name.ancestors().any(|a| changed.contains(a))
    }

    fn random(seed: &mut u64, below: u64) -> u64 {
        *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (*seed >> 33) % below
    }

    /// Names that are close in bytes and far apart in the tree are among them:
    /// `a`, `a-b`, `a.b`, `a/b`.
    fn name(seed: &mut u64) -> PathBuf {
        const PARTS: [&str; 7] = ["a", "a-b", "a.b", "b", "ab", "A", "é"];
        let parts = random(seed, 5);
        (0..parts)
            .map(|_| PARTS[random(seed, 7) as usize])
            .collect()
    }

    #[test]
    fn what_is_below_a_changed_folder_is_what_a_look_at_every_name_finds() {
        for seed in 0..400 {
            let seed = &mut (seed * 7919 + 1);
            let mut names = Names::default();
            let mut plain: BTreeMap<u32, Vec<PathBuf>> = BTreeMap::new();
            let (mut set, mut map) = (BTreeSet::new(), BTreeMap::new());
            for round in 0..6 {
                for _ in 0..random(seed, 60) {
                    let (wd, name) = (random(seed, 40) as u32, name(seed));
                    let old = plain.entry(wd).or_default();
                    assert_eq!(names.add(wd, &name), !old.contains(&name));
                    if !old.contains(&name) {
                        old.push(name.clone());
                    }
                    set.insert(name.clone());
                    map.insert(name, round);
                }
                if random(seed, 3) == 0 {
                    let wd = random(seed, 40) as u32;
                    names.remove(wd);
                    plain.remove(&wd);
                }
                let one = name(seed);
                let of: Vec<u32> = names.watches(&one).collect();
                let has = plain.iter().filter(|(_, names)| names.contains(&one));
                assert_eq!(of, has.map(|(wd, _)| *wd).collect::<Vec<_>>());
                if random(seed, 3) == 0 {
                    names.forget(&one);
                    plain.values_mut().for_each(|n| n.retain(|n| *n != one));
                }
                // The root itself is rare: it takes all.
                let many = random(seed, 4);
                let changed = (0..many).map(|_| name(seed)).collect::<BTreeSet<_>>();
                for top in &changed {
                    names.forget_below(top);
                    set.forget_below(top);
                    map.forget_below(top);
                }
                let left = |names: &mut Vec<PathBuf>| names.retain(|n| stays(n, &changed));
                plain.values_mut().for_each(left);
                // What had a name again in between is not taken back.
                let bare = plain.extract_if(.., |_, names| names.is_empty());
                let bare: Vec<u32> = bare.map(|(wd, _)| wd).collect();
                let took = std::iter::from_fn(|| names.take_bare()).collect::<Vec<_>>();
                assert_eq!(took, bare);
                let all: BTreeMap<u32, Vec<PathBuf>> = names
                    .iter()
                    .map(|(wd, names)| (wd, names.iter().map(|n| n.to_path_buf()).collect()))
                    .collect();
                assert_eq!(all, plain, "seed {seed}, {changed:?}");
                assert_eq!(
                    names.by_name.len(),
                    plain.values().map(Vec::len).sum::<usize>()
                );
                for name in set.iter().chain(map.keys()) {
                    assert!(stays(name, &changed), "{name:?} {changed:?}");
                }
                assert!(set.iter().eq(map.keys()));
            }
        }
    }

    #[test]
    fn nothing_is_lost_that_is_not_below() {
        let all = ["a", "a-b", "a.b/c", "a/b", "a/b/c", "a/b-c", "ab", "b"];
        let mut set: BTreeSet<PathBuf> = all.iter().map(PathBuf::from).collect();
        set.forget_below(Path::new("a/b"));
        set.forget_below(Path::new("nowhere"));
        let left = ["a", "a-b", "a.b/c", "a/b-c", "ab", "b"];
        assert_eq!(set, left.iter().map(PathBuf::from).collect());
    }
}
