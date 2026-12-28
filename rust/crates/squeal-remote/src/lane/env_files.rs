//! Env files that are not sent (032-1096). Git ignores most of them, and what
//! it ignores never leaves this machine.
use super::*;
use crate::tree::tree_paths_for;
use std::collections::HashSet;

impl Lane {
    /// Of the env files that this answer to `Method::Environment` says are there,
    /// those that Git does not know here. One side has them, or each its own, and
    /// no run changes that: they are no difference to refuse a run for. The key
    /// of the engine says that they were not sent.
    pub(super) fn unsent(&self, environments: &Value) -> Result<HashSet<JsString>> {
        let mut found = vec![];
        for runner in list(environments) {
            let Some(names) = runner.get("optionalFiles") else {
                continue;
            };
            let there = paths(&runner["files"]);
            found.extend(paths(names).into_iter().filter(|p| there.contains(p)));
        }
        if found.is_empty() {
            return Ok(HashSet::new());
        }
        let sent = tree_paths_for(&self.o.env, &found)?;
        found.retain(|p| !sent.contains(p));
        let mut told = self.unsent.lock().unwrap();
        let mut new = found.clone();
        new.retain(|p| told.insert(p.clone()));
        if !new.is_empty() {
            (self.o.log)(&format!(
                "remote {}: {} is not sent, since Git does not know it here; tests there run without the values of this machine",
                self.target(),
                shown(&new)
            ));
        }
        Ok(found.into_iter().collect())
    }
}
