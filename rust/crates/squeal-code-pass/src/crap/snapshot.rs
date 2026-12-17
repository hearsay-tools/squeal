//! Read raw metadata and records, then fetch only the counts, states and
//! immutable part ids needed by changed signatures. All decoding is outside SQL.
use super::{Condition, Step, loaders::Signature, seed::Checks, step::meta};
use crate::store::{
    COVERAGE_RECORD_VERSION, CodeCheck, CodeFile, CodeState, CountRow, Parts, Record, Recount,
    StoreTx,
};
use rusqlite::{Result, Transaction};
use squeal_json::Value;
use std::collections::{HashMap, HashSet, hash_map::Entry};

pub struct Cursor<'a> {
    step: &'a Step<'a>,
    summary: Option<String>,
    pulled: Option<String>,
    failed: Option<String>,
    files: Vec<CodeFile>,
    records: HashMap<&'a str, Option<(i64, Vec<u8>)>>,
}
pub(super) struct Input<'a> {
    pub file: CodeFile,
    pub quiet: bool,
    pub signature: Signature<'a>,
    pub count: Option<CountRow>,
    pub prior: Prior,
}
#[derive(Default)]
pub(super) struct Prior {
    pub states: Vec<CodeState>,
    pub edits: HashMap<CodeCheck, i64>,
    pub evidence: Option<String>,
}
pub struct Plan<'a> {
    pub(super) step: &'a Step<'a>,
    pub(super) files: Vec<Input<'a>>,
    pub(super) summary: Value,
    pub(super) failed: Value,
    pub(super) pulled: Value,
    pub(super) checks: Checks,
    pub(super) records: HashMap<&'a str, Record>,
}
pub struct Snapshot<'a> {
    pub(super) plan: Plan<'a>,
    pub(super) parts: Parts,
    pub(super) recount: Recount,
}
impl Step<'_> {
    /// Serialize with complexity passes for this worktree. A new coverage
    /// timestamp after this snapshot calls for another step, even at this revision.
    pub fn read(&self, tx: &Transaction<'_>) -> Result<Cursor<'_>> {
        let db = StoreTx::new(tx);
        let w = self.worktree;
        let mut records = HashMap::new();
        let mut files = Vec::new();
        if self.crap || self.uncovered {
            files = db.files(w)?;
            if self.listed {
                for file in &files {
                    for loader in self.loaders.get(file.path.as_str()).into_iter().flatten() {
                        if let Condition::Ready(key) = loader.condition
                            && let Entry::Vacant(slot) = records.entry(key)
                        {
                            slot.insert(db.record(key, COVERAGE_RECORD_VERSION)?);
                        }
                    }
                }
            }
        }
        Ok(Cursor {
            step: self,
            files,
            records,
            summary: db.meta(&format!("coverage:{w}"))?,
            failed: db.meta(&format!("uncountable:{w}"))?,
            pulled: db.meta(&format!("pulled:{w}"))?,
        })
    }
}
impl<'a> Cursor<'a> {
    /// Decode the summary, match policy and parse needed manifests after the read.
    pub fn plan(mut self) -> Result<Plan<'a>> {
        let mut summary = meta(self.summary);
        if summary["v"] != 1
            || summary["since"].as_i64().is_none()
            || summary["files"].as_object().is_none()
        {
            summary = Value::Null;
        }
        let (checks, files) = self.step.checks(self.files, &mut summary)?;
        let start = summary["provider"] != COVERAGE_RECORD_VERSION;
        let quiet: HashSet<_> = summary["quiet"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let mut needed = HashSet::new();
        let mut inputs = Vec::new();
        for file in files {
            let path = file.path.as_str();
            let q = checks.reseed || quiet.contains(path);
            let signature = Signature::new(
                &self.records,
                self.step,
                &file,
                &summary["files"][path],
                start,
                q,
            );
            needed.extend(signature.needed().iter().map(|&(_, key)| key));
            inputs.push(Input {
                file,
                quiet: q,
                signature,
                count: None,
                prior: Prior::default(),
            });
        }
        let records = needed
            .into_iter()
            .filter_map(|key| {
                let (_, bytes) = self.records.remove(key)??;
                Some((key, Record::new(bytes)?))
            })
            .collect();
        Ok(Plan {
            step: self.step,
            summary,
            failed: meta(self.failed),
            pulled: meta(self.pulled),
            files: inputs,
            checks,
            records,
        })
    }
}
impl<'a> Plan<'a> {
    pub fn read(mut self, tx: &Transaction<'_>) -> Result<Snapshot<'a>> {
        let db = StoreTx::new(tx);
        let w = self.step.worktree;
        let mut parts = Parts::default();
        for record in self.records.values() {
            record.read(&db, &mut parts)?;
        }
        self.checks.read_exclusions(&db, w)?;
        for input in &mut self.files {
            if input.signature.unchanged {
                continue;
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
