//! Read raw metadata, stored times and the records that a judgement needs,
//! then its counts, states and immutable parts. All decoding is outside SQL.
use super::{
    Condition, Memory, Step,
    evidence::{Signature, Tests},
    memory::ranks,
    seed::Checks,
    signature::Loads,
    step::meta,
};
use crate::store::{
    COVERAGE_RECORD_VERSION, CodeCheck, CodeFile, CodeState, CountRow, Parts, Record, Recount,
    StoreTx,
};
use rusqlite::{Result, Transaction};
use squeal_json::Value;
use std::collections::{HashMap, HashSet};

/// What a step did, for its tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    pub records: usize,
    pub signatures: usize,
    pub parts: usize,
    /// Files whose count, states and evidence were read.
    pub files: usize,
}
pub struct Cursor<'a> {
    plan: Plan<'a>,
    /// Records of tests by their place in the step, as this snapshot has them.
    records: Vec<(u32, Option<Vec<u8>>)>,
}
pub(super) struct Input {
    pub file: CodeFile,
    pub quiet: bool,
    pub signature: Signature,
    pub loads: Loads,
    pub count: Option<CountRow>,
    pub prior: Prior,
}
#[derive(Default)]
pub(super) struct Prior {
    pub states: Vec<CodeState>,
    pub edits: HashMap<CodeCheck, i64>,
    pub evidence: Option<String>,
    /// The store has these rows, no policy switch of this step takes any.
    pub stored: bool,
}
/// The store has it from the first part of a first judgement until all of it
/// is published. No file has this path, and what removes a worktree also
/// takes this key.
pub(super) fn begun(w: &str) -> String {
    format!("coverage:{w}:")
}
pub struct Plan<'a> {
    pub(super) step: &'a Step<'a>,
    pub(super) files: Vec<Input>,
    pub(super) summary: Value,
    pub(super) failed: Value,
    pub(super) pulled: Value,
    pub(super) checks: Checks,
    pub(super) tests: Tests<'a>,
    pub(super) odd: HashMap<u32, Record>,
    pub(super) work: Work,
    pub(super) wait: Option<i64>,
    /// A first judgement ended in the middle. What it wrote is there.
    pub(super) cut: bool,
}
pub struct Snapshot<'a> {
    pub(super) plan: Plan<'a>,
    pub(super) parts: Parts,
    pub(super) recount: Recount,
}
impl<'a> Step<'a> {
    /// Serialize with complexity passes for this worktree. A new coverage
    /// timestamp after this snapshot calls for another step, even at this
    /// revision. The records are those of the times in the signatures, so both
    /// come from this snapshot.
    pub fn read(&'a self, memory: &mut Memory, tx: &Transaction<'_>) -> Result<Cursor<'a>> {
        let db = StoreTx::new(tx);
        let w = self.worktree;
        let mut summary = meta(db.meta(&format!("coverage:{w}"))?);
        if summary["v"] != 1
            || summary["since"].as_i64().is_none()
            || summary["files"].as_object().is_none()
        {
            summary = Value::Null;
        }
        let idle = !self.crap && !self.uncovered;
        let inventory = if idle { Vec::new() } else { db.files(w)? };
        let (checks, files) = self.checks(inventory, &mut summary)?;
        let start = summary["provider"] != COVERAGE_RECORD_VERSION;
        let quiet: HashSet<_> = summary["quiet"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let mut failing = HashSet::new();
        let mut wait = None;
        if self.listed && !files.is_empty() {
            failing = db.failing(w)?;
            let times = self.tests.iter().map(|test| match test.condition {
                Condition::Ready(key) => db.stored_at(key, COVERAGE_RECORD_VERSION),
                _ => Ok(None),
            });
            let times = times.collect::<Result<_>>()?;
            wait = memory.follow(self, times);
        }
        let quiet = |file: &CodeFile| checks.reseed || quiet.contains(file.path.as_str());
        let (signed, signatures) = memory.sign(self, &files, |file, kept| {
            let before = &summary["files"][file.path.as_str()];
            let failing = failing.contains(&file.path);
            Signature::new(kept, file, before, start, quiet(file), failing).needs()
        });
        let mut inputs = Vec::with_capacity(files.len());
        for (file, (kept, loads)) in files.into_iter().zip(signed) {
            let before = &summary["files"][file.path.as_str()];
            let (quiet, failing) = (quiet(&file), failing.contains(&file.path));
            inputs.push(Input {
                signature: Signature::new(&kept, &file, before, start, quiet, failing),
                file,
                quiet,
                loads,
                count: None,
                prior: Prior::default(),
            });
        }
        let unread = memory.unread(inputs.iter().map(|i| &i.loads));
        let mut records = Vec::with_capacity(unread.len());
        for (test, key) in unread {
            let record = db.record(key, COVERAGE_RECORD_VERSION)?;
            records.push((test, record.map(|(_, bytes)| bytes)));
        }
        Ok(Cursor {
            plan: Plan {
                step: self,
                failed: meta(db.meta(&format!("uncountable:{w}"))?),
                pulled: meta(db.meta(&format!("pulled:{w}"))?),
                work: Work {
                    records: records.len(),
                    signatures,
                    parts: 0,
                    files: 0,
                },
                summary,
                files: inputs,
                checks,
                tests: Tests::default(),
                odd: HashMap::new(),
                wait,
                cut: false,
            },
            records,
        })
    }
}
impl<'a> Cursor<'a> {
    /// Learn the new records after the read. The same memory as in `read`.
    pub fn plan(self, memory: &mut Memory) -> Plan<'a> {
        let mut plan = self.plan;
        for (test, bytes) in self.records {
            let bytes = bytes.unwrap_or_default();
            if let Some(record) = memory.learn(&plan.step.names, test, bytes) {
                plan.odd.insert(test, record);
            }
        }
        for (test, code) in plan.files.iter_mut().flat_map(|i| &mut i.loads) {
            *code = memory.cover(*test, *code);
        }
        if plan.files.iter().any(|i| !i.loads.is_empty()) {
            plan.tests = ranks(plan.step);
        }
        plan
    }
}
impl<'a> Plan<'a> {
    pub fn read(mut self, tx: &Transaction<'_>) -> Result<Snapshot<'a>> {
        let db = StoreTx::new(tx);
        let w = self.step.worktree;
        let mut parts = Parts::default();
        for record in self.odd.values() {
            record.read(&db, &mut parts)?;
        }
        self.checks.read_exclusions(&db, w)?;
        self.cut = self.summary.is_null() && db.meta(&begun(w))?.is_some();
        let seeds = self.checks.reseed || self.summary["provider"] != COVERAGE_RECORD_VERSION;
        for input in &mut self.files {
            let before = &self.summary["files"][input.file.path.as_str()];
            if input.signature.unchanged || !seeds && input.signature.idle(before) {
                continue;
            }
            self.work.files += 1;
            for &(_, code) in &input.loads {
                parts.read(&db, i64::from(code) - 1)?;
            }
            let f = &input.file;
            input.count = db.count_row(&f.blob, &f.language, f.counter_version)?;
            let prior = &mut input.prior;
            prior.states = db.states_with_edits(w, &f.path, |c, rev| {
                prior.edits.insert(c.clone(), rev);
            })?;
            prior.evidence = db.meta(&format!("coverage:{w}:{}", f.path))?;
        }
        Ok(Snapshot {
            plan: self,
            parts,
            recount: Recount::read(&db, w)?,
        })
    }
}
