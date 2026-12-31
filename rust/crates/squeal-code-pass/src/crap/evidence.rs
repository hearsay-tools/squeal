//! A loader with the right blob contributes a source. Others may still block
//! judgement. Absence of a source differs from unread or stale bytes.
use super::{
    Pending, Unknown,
    memory::{ABSENT, UNREAD},
    signature::{Kept, Loads},
};
use crate::store::{CodeFile, CoverageRecord, CoverageSource, Parts};
use squeal_json::{Object, Value};
use squeal_keys::js::sorted_unique;
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// The signature of a file, beside what its last judgement stored.
pub(super) struct Signature {
    pub kept: Arc<Kept>,
    pub unchanged: bool,
    pub reuse_early: bool,
    /// An early judgement can only change a failure, or stand beside a skip.
    pub eligible: bool,
}
impl Signature {
    pub fn new(
        kept: &Arc<Kept>,
        file: &CodeFile,
        before: &Value,
        start: bool,
        quiet: bool,
        failing: bool,
    ) -> Self {
        let crew = &kept.crew;
        let signature = kept.signature.as_str();
        let skipped = crew.unknown == Some(Unknown::Skipped);
        Self {
            unchanged: !start
                && !quiet
                && !kept.early()
                && before["state"] == "judged"
                && before["signature"] == signature,
            reuse_early: !start
                && before["blob"] == file.blob.as_str()
                && before["early"] == signature
                && !(skipped && before["loaders"] != crew.set.as_str()),
            eligible: crew.ready > 0 && (skipped || failing),
            kept: kept.clone(),
        }
    }
    /// The judgement would write nothing: the file waits, or cannot be judged,
    /// and had no failure that a record may clear. `before` as in `new`.
    pub fn idle(&self, before: &Value) -> bool {
        let crew = &self.kept.crew;
        let drops = crew.unknown.is_some() && before["loaders"] != crew.set.as_str();
        self.kept.early() && !self.eligible && !drops
    }
    /// Whether the judgement looks at the records.
    pub fn needs(&self) -> bool {
        !self.unchanged && (!self.kept.early() || (self.eligible && !self.reuse_early))
    }
}

/// Test paths by rank, and the rank of each test of the step.
#[derive(Default)]
pub(super) struct Tests<'a> {
    pub names: Vec<&'a str>,
    pub ranks: Vec<u32>,
}
/// One record by path, for one that is no usual manifest.
pub(super) struct Indexed<'a> {
    sources: HashMap<&'a str, &'a CoverageSource>,
    unread: HashSet<&'a str>,
}
impl<'a> Indexed<'a> {
    pub fn new(record: &'a CoverageRecord) -> Self {
        let mut sources = HashMap::with_capacity(record.sources.len());
        for source in &record.sources {
            // The first one of a path, as in a search from the start.
            sources.entry(source.path.as_str()).or_insert(source);
        }
        Self {
            sources,
            unread: record.unread.iter().map(String::as_str).collect(),
        }
    }
}
/// The different sources of a file, each with the tests that recorded it.
#[derive(Default)]
pub(super) struct Sources<'a> {
    pub all: Vec<Cow<'a, CoverageSource>>,
    /// Ranks of test paths, one bit each.
    pub by: Vec<Vec<u64>>,
    pub names: &'a [&'a str],
    unread: bool,
}
impl<'a> Sources<'a> {
    pub fn read(
        file: &CodeFile,
        loads: &Loads,
        tests: &'a Tests<'a>,
        parts: &Parts,
        odd: &'a HashMap<u32, Option<Indexed<'a>>>,
        decoded: &mut usize,
    ) -> Self {
        let mut found = Self {
            names: &tests.names,
            ..Self::default()
        };
        let mut known: HashMap<u32, Option<usize>> = HashMap::new();
        let words = tests.names.len().div_ceil(64);
        for &(test, code) in loads {
            let mut add = |source: Option<Cow<'a, CoverageSource>>| {
                let source = source.filter(|s| s.blob == file.blob)?;
                found.all.push(source);
                found.by.push(vec![0; words]);
                Some(found.all.len() - 1)
            };
            let at = if let Some(record) = odd.get(&test) {
                match record {
                    Some(r) if r.unread.contains(file.path.as_str()) => None,
                    Some(r) => match r.sources.get(file.path.as_str()) {
                        Some(&source) => add(Some(Cow::Borrowed(source))),
                        None => continue,
                    },
                    None => None,
                }
            } else {
                match code {
                    ABSENT => continue,
                    UNREAD => None,
                    code => *known.entry(code).or_insert_with(|| {
                        *decoded += 1;
                        add(parts
                            .source(&file.path, i64::from(code) - 1)
                            .map(Cow::Owned))
                    }),
                }
            };
            if let Some(at) = at {
                let rank = tests.ranks[test as usize];
                found.by[at][rank as usize / 64] |= 1 << (rank % 64);
            } else {
                found.unread = true;
            }
        }
        found
    }
}

pub(super) struct Evidence<'a> {
    pub sources: Sources<'a>,
    pub ready: usize,
    pub pending: Option<Pending>,
    pub unknown: Option<Unknown>,
    pub drop: bool,
    pub summary: Object,
    pub unchanged: bool,
    pub signature: String,
    pub reuse_early: bool,
    pub eligible: bool,
}
impl<'a> Evidence<'a> {
    pub fn early(&self) -> bool {
        self.pending.is_some() || self.unknown.is_some()
    }
    pub fn new(sign: Signature, sources: Sources<'a>, file: &CodeFile, before: &Value) -> Self {
        let crew = &sign.kept.crew;
        let (pending, mut unknown) = (crew.pending, crew.unknown);
        let signature = sign.kept.signature.clone();
        let set = crew.set.as_str();
        if sources.unread && pending.is_none() && unknown.is_none() {
            unknown = Some(Unknown::Unread);
        }
        let drop = unknown.is_some() && before["loaders"] != set;
        let mut summary = Object::new();
        if let Some(cause) = unknown {
            summary.insert("state", "unknown");
            summary.insert("blob", &file.blob);
            summary.insert("cause", cause.name());
            summary.insert("loaders", set);
            if cause == Unknown::NoRecord && !crew.runners.is_empty() {
                summary.insert("runners", sorted_unique(&crew.runners));
            }
        } else if let Some(reason) = pending {
            summary.insert("state", "pending");
            summary.insert("blob", &file.blob);
            summary.insert("reason", reason.name());
            summary.insert("waiting", crew.waiting);
            if let Some(set) = before["loaders"].as_str() {
                summary.insert("loaders", set);
            }
        } else {
            summary.insert("state", "judged");
            summary.insert("blob", &file.blob);
            summary.insert("signature", &signature);
            summary.insert("loaders", set);
        }
        Self {
            sources,
            ready: crew.ready,
            pending,
            unknown,
            drop,
            summary,
            unchanged: sign.unchanged,
            signature,
            reuse_early: sign.reuse_early,
            eligible: sign.eligible,
        }
    }
}
