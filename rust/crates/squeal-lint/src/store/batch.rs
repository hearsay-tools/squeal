//! One keying, part, or metadata update. Preserve statement order: generated
//! check and transition ids are observable. Encode findings before submission.
use super::{LintTx, codec::encode};
use crate::core::*;
use rusqlite::{Error, Result, Transaction};
use std::{collections::HashSet, sync::Arc};

#[derive(Default)]
pub struct LintBatch {
    writes: Vec<Write>,
    needs: Option<Arc<LintNeeds>>,
}

/// The paths that the answers of a batch depend on. An owner that has a newer
/// revision can still store such a batch, if none of them changed (032-1225).
#[derive(Debug, Default)]
pub struct LintNeeds(pub HashSet<String>);
impl LintNeeds {
    /// Whether an edit of `path` can change the answers. Also by its name alone:
    /// settings and packages reach a tool in ways that nobody observes.
    pub fn reach(&self, path: &str) -> bool {
        let name = path.rsplit('/').next().unwrap_or_default();
        let settings = ["package.json", "tsconfig", "jsconfig"];
        name.starts_with('.')
            || settings.iter().any(|s| name.starts_with(s))
            || crate::pass::settings(path)
            || self.0.contains(path)
    }
}

enum Write {
    Expect(String, Option<String>),
    Set(String, String),
    Delete(String),
    Use(LintCheckId, String, i64),
    Put(LintResult, String, i64),
    Append(LintTransition, String, String),
    States(Vec<LintKnownState>),
    Remove(String, Vec<LintCheckId>),
}

impl LintBatch {
    /// No transaction control. Return any error to the writer for rollback.
    pub fn apply(&self, tx: &Transaction<'_>) -> Result<()> {
        let db = LintTx::new(tx);
        for op in &self.writes {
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
                Write::Put(r, findings, at) => db.put_encoded(r, findings, *at)?,
                Write::Append(t, added, removed) => db.append_encoded(t, added, removed)?,
                Write::States(states) => db.upsert_states(states)?,
                Write::Remove(id, checks) => db.remove_states(id, checks)?,
            }
        }
        Ok(())
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.writes.is_empty()
    }
    /// None: only an owner whose revision did not move can store it.
    pub fn needs(&self) -> Option<Arc<LintNeeds>> {
        self.needs.clone()
    }
    pub(crate) fn depends(&mut self, needs: Option<LintNeeds>) {
        self.needs = needs.map(Arc::new);
    }
    pub(crate) fn expect(&mut self, key: &str, before: Option<String>) {
        self.writes.push(Write::Expect(key.into(), before));
    }
    pub(crate) fn set(&mut self, key: &str, value: String) {
        self.writes.push(Write::Set(key.into(), value));
    }
    pub(crate) fn delete(&mut self, key: &str) {
        self.writes.push(Write::Delete(key.into()));
    }
    pub(crate) fn touch(&mut self, result: &LintResult, at: i64) {
        self.writes
            .push(Write::Use(result.check.clone(), result.key.clone(), at));
    }
    pub(crate) fn put(&mut self, mut result: LintResult, at: i64) {
        let findings = encode(&std::mem::take(&mut result.findings));
        self.writes.push(Write::Put(result, findings, at));
    }
    pub(crate) fn append(&mut self, mut t: LintTransition) {
        let added = encode(&std::mem::take(&mut t.change.added));
        let removed = encode(&std::mem::take(&mut t.change.removed));
        self.writes.push(Write::Append(t, added, removed));
    }
    pub(crate) fn states(&mut self, states: Vec<LintKnownState>) {
        self.writes.push(Write::States(states));
    }
    pub(crate) fn remove(&mut self, id: &str, checks: Vec<LintCheckId>) {
        self.writes.push(Write::Remove(id.into(), checks));
    }
}
