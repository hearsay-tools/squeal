//! What earlier judgements of one worktree learned about its tests and their
//! records (032-552). Facts only, never a verdict: a judgement with an empty
//! memory leaves the same rows, it only reads and hashes more.
//!
//! A record is known by its key and stored time, as in the stored signatures.
//! Each writer, of this daemon and of stable, stores over a record at a later
//! time than it had. A pruned record is absent at the next step, which forgets
//! it, or is back at the later time of a new run. Only a clock set back could
//! repeat a time, so a step at an earlier time than the last forgets all.
//! Part ids are never used again, and a judgement reads the bytes of its parts
//! again, so a pruned part counts as unread.
use super::{
    Condition, Names, Step, Unknown, Walk,
    evidence::Tests,
    signature::{Kept, Loads, Row, sign},
};
use crate::store::{CodeFile, Record, parts};
use squeal_keys::js::{compare_utf16, sort_utf16};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// What a record says about one path of its test's walk. Others are a part id
/// plus one.
pub(super) const ABSENT: u32 = 0;
pub(super) const UNREAD: u32 = 1;

#[derive(Default)]
pub struct Memory {
    /// In the order of the last step's tests.
    tests: Vec<Known>,
    files: HashMap<String, Arc<Kept>>,
    /// The time of the last step.
    at: i64,
}
struct Known {
    id: String,
    walk: Arc<dyn Walk>,
    key: String,
    /// The condition, with an empty key.
    condition: Condition<'static>,
    runner: Option<String>,
    /// When its record was stored.
    at: Option<i64>,
    cover: Cover,
}
pub(super) enum Cover {
    /// No judgement needed it so far.
    New,
    /// Not the usual manifest. Its bytes are read and decoded as a whole.
    Odd,
    Bad,
    /// One for each entry of the walk.
    Parts(Box<[u32]>),
}

fn same(a: &Arc<dyn Walk>, b: &Arc<dyn Walk>) -> bool {
    Arc::ptr_eq(a, b) || a.slots().eq(b.slots())
}
impl Memory {
    /// Take over this step's tests. `times` has the stored time of each ready
    /// record. Returns when the first record that is missing stops to be one
    /// to wait for.
    pub(super) fn follow(&mut self, step: &Step, times: Vec<Option<i64>>) -> Option<i64> {
        let mut wait: Option<i64> = None;
        if step.at < self.at {
            *self = Self::default();
        }
        self.at = step.at;
        let mut old: HashMap<_, _> = (self.tests.drain(..))
            .map(|known| (known.id.clone(), known))
            .collect();
        let mut moved = Vec::new();
        for (test, at) in step.tests.iter().zip(times) {
            let id = format!("{}\0{}", test.project, test.test_path);
            let mut runner = test.runner;
            let missing = at.is_none() && matches!(test.condition, Condition::Ready(_));
            let (key, condition) = match test.condition {
                Condition::Ready(_) if missing && test.until.is_some_and(|t| t <= step.at) => {
                    // The runner gives records, only this result has none.
                    runner = None;
                    ("", Condition::Unknown(Unknown::NoRecord))
                }
                Condition::Ready(key) => {
                    if missing {
                        wait = wait.into_iter().chain(test.until).min();
                    }
                    (key, Condition::Ready(""))
                }
                Condition::Pending(p) => ("", Condition::Pending(p)),
                Condition::Unknown(u) => ("", Condition::Unknown(u)),
            };
            let mut next = Known {
                walk: test.walk.clone(),
                key: key.into(),
                condition,
                runner: runner.map(Into::into),
                at,
                cover: Cover::New,
                id,
            };
            if let Some(known) = old.remove(&next.id) {
                let walk = same(&known.walk, &next.walk);
                if walk && known.key == next.key && known.at == next.at {
                    next.cover = known.cover;
                    if known.condition == next.condition && known.runner == next.runner {
                        self.tests.push(next);
                        continue;
                    }
                }
                moved.push(known.walk);
            }
            moved.push(next.walk.clone());
            self.tests.push(next);
        }
        moved.extend(old.into_values().map(|known| known.walk));
        if !self.files.is_empty() {
            for name in moved
                .iter()
                .flat_map(|w| w.slots())
                .filter_map(|s| step.names.get(s))
            {
                self.files.remove(name);
            }
        }
        wait
    }
    /// The signature of each file, and the tests that load it if `wanted`.
    /// The second number counts the signatures that this call made.
    pub(super) fn sign(
        &mut self,
        step: &Step,
        files: &[CodeFile],
        wanted: impl Fn(&CodeFile, &Arc<Kept>) -> bool,
    ) -> (Vec<(Arc<Kept>, Loads)>, usize) {
        let mut found: Vec<_> = (files.iter())
            .map(|f| self.files.get(&f.path).filter(|k| k.fits(f, step)).cloned())
            .collect();
        let open: Vec<bool> = (files.iter().zip(&found))
            .map(|(f, k)| k.as_ref().is_none_or(|k| wanted(f, k)))
            .collect();
        let rows = if step.listed && open.contains(&true) {
            self.rows()
        } else {
            Vec::new()
        };
        let mut loads = self.loads(&step.names, files, &open, &rows);
        let stale: Vec<_> = (0..files.len()).filter(|&i| found[i].is_none()).collect();
        for (i, kept) in sign(step, files, &stale, &loads, &rows) {
            found[i] = Some(Arc::new(kept));
        }
        self.files = if step.listed {
            (files.iter().zip(&found))
                .map(|(f, k)| (f.path.clone(), k.clone().unwrap()))
                .collect()
        } else {
            HashMap::new()
        };
        for (i, load) in loads.iter_mut().enumerate() {
            if wanted(&files[i], found[i].as_ref().unwrap()) {
                load.retain(|&(t, _)| self.tests[t as usize].at.is_some());
            } else {
                *load = Loads::new();
            }
        }
        let signed = found.into_iter().map(Option::unwrap).zip(loads).collect();
        (signed, stale.len())
    }
    fn rows(&self) -> Vec<Row<'_>> {
        let mut sorted: Vec<_> = (0..self.tests.len()).collect();
        sorted.sort_by(|&a, &b| compare_utf16(&self.tests[a].id, &self.tests[b].id));
        let mut rows: Vec<_> = (self.tests.iter())
            .map(|t| Row {
                id: &t.id,
                rank: 0,
                line: t.at.map(|at| format!("{} {at}", t.key)),
                condition: t.condition,
                runner: t.runner.as_deref(),
            })
            .collect();
        for (rank, t) in sorted.into_iter().enumerate() {
            rows[t].rank = rank as u32;
        }
        rows
    }
    /// For each open file, the tests that load it and where in their walks,
    /// in the order of the rows' lines.
    fn loads(&self, names: &Names, files: &[CodeFile], open: &[bool], rows: &[Row]) -> Vec<Loads> {
        let mut loads = vec![Loads::new(); files.len()];
        if rows.is_empty() {
            return loads;
        }
        let paths: HashMap<_, _> = (files.iter().enumerate())
            .filter(|(i, _)| open[*i])
            .map(|(i, f)| (f.path.as_str(), i as u32))
            .collect();
        let mut at = vec![u32::MAX; names.len()];
        for (slot, name) in names.slots() {
            if let Some(&i) = paths.get(name) {
                at[slot] = i;
            }
        }
        let of = |slot: usize| at.get(slot).copied().filter(|&i| i != u32::MAX);
        let mut sizes = vec![0; files.len()];
        for i in (self.tests.iter())
            .flat_map(|t| t.walk.slots())
            .filter_map(of)
        {
            sizes[i as usize] += 1;
        }
        for (load, size) in loads.iter_mut().zip(sizes) {
            load.reserve_exact(size);
        }
        let mut order: Vec<_> = (0..self.tests.len()).collect();
        order.sort_by(|&a, &b| match (&rows[a].line, &rows[b].line) {
            (Some(a), Some(b)) => compare_utf16(a, b),
            (a, b) => a.is_some().cmp(&b.is_some()),
        });
        for t in order {
            for (place, slot) in self.tests[t].walk.slots().enumerate() {
                if let Some(i) = of(slot) {
                    loads[i as usize].push((t as u32, place as u32));
                }
            }
        }
        loads
    }
    /// The tests of these loads whose record must be read now.
    pub(super) fn unread<'a>(
        &'a self,
        loads: impl Iterator<Item = &'a Loads>,
    ) -> Vec<(u32, &'a str)> {
        let mut seen = vec![false; self.tests.len()];
        for &(t, _) in loads.flatten() {
            seen[t as usize] = true;
        }
        (self.tests.iter().enumerate())
            .filter(|(t, known)| seen[*t] && matches!(known.cover, Cover::New | Cover::Odd))
            .map(|(t, known)| (t as u32, known.key.as_str()))
            .collect()
    }
    /// Learn a record from the bytes stored at its known time. Only an odd one
    /// comes back.
    pub(super) fn learn(&mut self, names: &Names, test: u32, bytes: Vec<u8>) -> Option<Record> {
        let known = &mut self.tests[test as usize];
        let Some(record) = Record::new(bytes) else {
            known.cover = Cover::Bad;
            return None;
        };
        let Some(parts) = record.manifest() else {
            known.cover = Cover::Odd;
            return Some(record);
        };
        known.cover = cover(parts, &known.walk, names);
        matches!(known.cover, Cover::Odd).then_some(record)
    }
    /// What the record of this test says about this place of its walk.
    pub(super) fn cover(&self, test: u32, place: u32) -> u32 {
        match &self.tests[test as usize].cover {
            Cover::Parts(parts) => parts[place as usize],
            Cover::Bad => UNREAD,
            Cover::New | Cover::Odd => ABSENT,
        }
    }
    /// The heap of these facts, without the walks and names it shares.
    pub fn bytes(&self) -> usize {
        let tests = self.tests.capacity() * size_of::<Known>();
        let texts = |t: &Known| {
            t.id.capacity() + t.key.capacity() + t.runner.as_ref().map_or(0, String::capacity)
        };
        let covers = |t: &Known| match &t.cover {
            Cover::Parts(parts) => size_of_val(&**parts),
            _ => 0,
        };
        let known: usize = self.tests.iter().map(|t| texts(t) + covers(t)).sum();
        let mut shared = HashSet::new();
        let entry = size_of::<(String, Arc<Kept>)>() + 1;
        let files: usize = (self.files.iter())
            .map(|(path, kept)| path.capacity() + kept.bytes(&mut shared))
            .sum();
        tests + known + files + self.files.capacity() * entry
    }
}
fn cover(manifest: &parts::Manifest, walk: &Arc<dyn Walk>, names: &Names) -> Cover {
    let mut found = HashMap::with_capacity(manifest.parts.len());
    for (path, id) in &manifest.parts {
        let Some(code) = u32::try_from(*id).ok().and_then(|id| id.checked_add(1)) else {
            return Cover::Odd;
        };
        if found.insert(path.as_str(), code).is_some() {
            return Cover::Odd;
        }
    }
    for path in &manifest.unread {
        found.insert(path, UNREAD);
    }
    let of = |slot| names.get(slot).and_then(|name| found.get(name));
    Cover::Parts(
        (walk.slots())
            .map(|s| of(s).copied().unwrap_or(ABSENT))
            .collect(),
    )
}

/// Paths of tests by rank, and the rank of each test's path.
pub(super) fn ranks<'a>(step: &Step<'a>) -> Tests<'a> {
    let mut names: Vec<_> = step.tests.iter().map(|t| t.test_path).collect();
    sort_utf16(&mut names);
    names.dedup();
    let at: HashMap<_, _> = names.iter().enumerate().map(|(i, &n)| (n, i)).collect();
    let ranks = (step.tests.iter())
        .map(|t| at[t.test_path] as u32)
        .collect();
    Tests { names, ranks }
}
