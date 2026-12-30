//! One keying, part, or metadata update. Preserve statement order: generated
//! check and transition ids are observable. Encode findings before submission.
use super::{LintTx, codec::encode};
use crate::core::*;
use rusqlite::{Error, Result, Transaction};

#[derive(Default)]
pub struct LintBatch(Vec<Write>);

enum Write {
    Expect(String, Option<String>),
    Set(String, String),
    Delete(String),
    Use(LintCheckId, String, i64),
    /// The last says that its inputs were proven to stand still while it was made.
    Put(LintResult, String, i64, bool),
    Append(LintTransition, String, String),
    States(Vec<LintKnownState>),
    Remove(String, Vec<LintCheckId>),
}

impl LintBatch {
    /// No transaction control. Return any error to the writer for rollback.
    pub fn apply(&self, tx: &Transaction<'_>) -> Result<()> {
        let db = LintTx::new(tx);
        for op in &self.0 {
            match op {
                Write::Expect(key, before) => {
                    if &db.meta(key)? != before {
                        return Err(Error::InvalidParameterName(format!(
                            "lint snapshot changed: {key}"
                        )));
                    }
                }
                Write::Set(k, v) => db.set_meta(k, v)?,
                Write::Delete(k) => db.delete_meta(k)?,
                Write::Use(check, key, at) => db.use_result(check, key, *at)?,
                Write::Put(r, findings, at, _) => db.put_encoded(r, findings, *at)?,
                Write::Append(t, added, removed) => db.append_encoded(t, added, removed)?,
                Write::States(states) => db.upsert_states(states)?,
                Write::Remove(id, checks) => db.remove_states(id, checks)?,
            }
        }
        Ok(())
    }
    /// Any new results that hold for every revision, also for one that superseded
    /// the pass: the bytes their keys name are those the tool read (032-1209).
    pub fn has_results(&self) -> bool {
        self.0.iter().any(|op| matches!(op, Write::Put(.., true)))
    }
    /// As `apply`, for those results alone: no state, transition or record.
    pub fn apply_results(&self, tx: &Transaction<'_>) -> Result<()> {
        let db = LintTx::new(tx);
        for op in &self.0 {
            if let Write::Put(r, findings, at, true) = op {
                db.put_encoded(r, findings, *at)?;
            }
        }
        Ok(())
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn expect(&mut self, key: &str, before: Option<String>) {
        self.0.push(Write::Expect(key.into(), before));
    }
    pub(crate) fn set(&mut self, key: &str, value: String) {
        self.0.push(Write::Set(key.into(), value));
    }
    pub(crate) fn delete(&mut self, key: &str) {
        self.0.push(Write::Delete(key.into()));
    }
    pub(crate) fn touch(&mut self, result: &LintResult, at: i64) {
        self.0
            .push(Write::Use(result.check.clone(), result.key.clone(), at));
    }
    pub(crate) fn put(&mut self, mut result: LintResult, at: i64, holds: bool) {
        let findings = encode(&std::mem::take(&mut result.findings));
        self.0.push(Write::Put(result, findings, at, holds));
    }
    pub(crate) fn append(&mut self, mut t: LintTransition) {
        let added = encode(&std::mem::take(&mut t.change.added));
        let removed = encode(&std::mem::take(&mut t.change.removed));
        self.0.push(Write::Append(t, added, removed));
    }
    pub(crate) fn states(&mut self, states: Vec<LintKnownState>) {
        self.0.push(Write::States(states));
    }
    pub(crate) fn remove(&mut self, id: &str, checks: Vec<LintCheckId>) {
        self.0.push(Write::Remove(id.into(), checks));
    }
}
