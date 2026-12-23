//! What a judgement of one file depends on, before any record is read. The
//! texts under both hashes are stored, and stable reads them after a rollback.
use super::{Condition, Pending, Step, Unknown};
use crate::store::CodeFile;
use squeal_json::number;
use squeal_keys::digest::{sha1_16, sha1_hex};
use std::{
    collections::{HashMap, HashSet, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    sync::Arc,
};

/// Tests by their place in the step, each with a place in its own walk.
pub(super) type Loads = Vec<(u32, u32)>;

/// One test of this step.
pub(super) struct Row<'a> {
    pub id: &'a str,
    /// The place of `id` among the sorted ones.
    pub rank: u32,
    /// The key and stored time of a ready record.
    pub line: Option<String>,
    pub condition: Condition<'static>,
    pub runner: Option<&'a str>,
}
/// It holds until a test that loads the file, or its record, moves.
pub(super) struct Kept {
    blob: String,
    counter: i64,
    threshold: u64,
    pub signature: String,
    pub crew: Arc<Crew>,
}
/// The tests that load a file. Files that the same tests load share it.
#[derive(Default)]
pub(super) struct Crew {
    pub ready: usize,
    pub pending: Option<Pending>,
    pub unknown: Option<Unknown>,
    pub waiting: i64,
    pub set: String,
    pub runners: Vec<String>,
}
impl Kept {
    pub fn fits(&self, file: &CodeFile, step: &Step) -> bool {
        step.listed
            && self.blob == file.blob
            && self.counter == file.counter_version
            && self.threshold == step.threshold.to_bits()
    }
    pub fn early(&self) -> bool {
        self.crew.pending.is_some() || self.crew.unknown.is_some()
    }
    pub fn bytes(&self, shared: &mut HashSet<*const Crew>) -> usize {
        let mut all = size_of::<Self>() + self.blob.capacity() + self.signature.capacity();
        if shared.insert(Arc::as_ptr(&self.crew)) {
            all += size_of::<Crew>() + self.crew.set.capacity();
            all += self
                .crew
                .runners
                .iter()
                .map(String::capacity)
                .sum::<usize>();
        }
        all
    }
}
impl Crew {
    fn new(step: &Step, loads: &Loads, rows: &[Row]) -> Self {
        if !step.listed {
            return Self {
                pending: Some(Pending::Run),
                set: "no-loader".into(),
                ..Self::default()
            };
        }
        let mut crew = Self {
            unknown: loads.is_empty().then_some(Unknown::NoLoader),
            ..Self::default()
        };
        let mut tests = Vec::with_capacity(loads.len());
        for &(t, _) in loads {
            let row = &rows[t as usize];
            if row.condition != Condition::Pending(Pending::Imports) {
                tests.push((row.rank, t));
            }
            let reason = match row.condition {
                Condition::Ready(_) if row.line.is_some() => {
                    crew.ready += 1;
                    continue;
                }
                Condition::Ready(_) => Pending::Record,
                Condition::Pending(reason) => reason,
                Condition::Unknown(cause) => {
                    crew.unknown = Some(crew.unknown.map_or(cause, |old| old.min(cause)));
                    crew.runners.extend(row.runner.map(Into::into));
                    continue;
                }
            };
            crew.waiting += 1;
            crew.pending = Some(crew.pending.map_or(reason, |old| old.min(reason)));
        }
        tests.sort_unstable();
        let ids: Vec<_> = tests.iter().map(|&(_, t)| rows[t as usize].id).collect();
        crew.set = if ids.is_empty() {
            "no-loader".into()
        } else {
            sha1_16(&ids.join("\n"))
        };
        crew
    }
}

/// Sign the files at these indexes. `loads` are in the order of the lines.
/// Files with equal loads need the text of their lines only once.
pub(super) fn sign(
    step: &Step,
    files: &[CodeFile],
    which: &[usize],
    loads: &[Loads],
    rows: &[Row],
) -> Vec<(usize, Kept)> {
    let tests = |i: usize| loads[i].iter().map(|&(t, _)| t);
    let mut groups: HashMap<u64, Vec<Vec<usize>>> = HashMap::new();
    for &i in which {
        let mut hash = DefaultHasher::new();
        tests(i).for_each(|t| t.hash(&mut hash));
        let near = groups.entry(hash.finish()).or_default();
        match near.iter_mut().find(|g| tests(g[0]).eq(tests(i))) {
            Some(group) => group.push(i),
            None => near.push(vec![i]),
        }
    }
    let mut signed = Vec::with_capacity(which.len());
    for group in groups.into_values().flatten() {
        let crew = Arc::new(Crew::new(step, &loads[group[0]], rows));
        let mut lines = String::new();
        for line in tests(group[0]).filter_map(|t| rows[t as usize].line.as_deref()) {
            lines.push('\n');
            lines.push_str(line);
        }
        for i in group {
            let file = &files[i];
            let head = format!(
                "{}\ncounter {}\ncrap {}",
                file.blob,
                file.counter_version,
                number(step.threshold)
            );
            let kept = Kept {
                blob: file.blob.clone(),
                counter: file.counter_version,
                threshold: step.threshold.to_bits(),
                signature: sha1_hex(&[head.as_bytes(), lines.as_bytes()]),
                crew: crew.clone(),
            };
            signed.push((i, kept));
        }
    }
    signed
}
