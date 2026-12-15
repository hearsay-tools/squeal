//! A pending or unknown judgment preserves the last comparable result, not a pass.
use super::*;
use crate::surface::findings_of;
impl Round<'_> {
    pub fn check(&self, id: Id) -> LintCheckId {
        LintCheckId {
            path: self.paths.name(id).into(),
            tool: self.o.tool,
        }
    }
    pub fn moved(&self, id: Id, reason: Option<String>) -> LintKnownState {
        let outcome = if reason.is_some() {
            LintOutcome::Unknown
        } else {
            LintOutcome::Pending
        };
        self.state(
            id,
            outcome,
            self.states.get(&id).and_then(|s| s.judged.clone()),
            reason,
        )
    }
    fn state(
        &self,
        id: Id,
        outcome: LintOutcome,
        judged: Option<LintJudged>,
        reason: Option<String>,
    ) -> LintKnownState {
        let changed_at = self
            .states
            .get(&id)
            .filter(|s| s.outcome == outcome)
            .map_or(self.source.revision, |s| s.changed_at);
        LintKnownState {
            worktree_id: self.o.worktree_id.clone(),
            check: self.check(id),
            outcome,
            judged,
            stale: false,
            reason,
            changed_at,
        }
    }
    pub fn result_of(&self, id: Id, keys: &Keys, findings: Vec<LintFinding>) -> LintResult {
        LintResult {
            check: self.check(id),
            key: keys.keys[&id].clone(),
            outcome: if findings.is_empty() {
                JudgedOutcome::Pass
            } else {
                JudgedOutcome::Fail
            },
            fingerprint: lint_fingerprint(&findings),
            findings,
            tool_version: keys.basis.tool_version.clone(),
            linted_at: self.source.now,
        }
    }
    fn change(
        &self,
        db: &LintStore,
        id: Id,
        after: Option<&[LintFinding]>,
        cause: LintCause,
    ) -> Result<Option<LintChange>> {
        let Some(prior) = self.states.get(&id).filter(|s| s.judged.is_some()) else {
            return Ok(lint_transition(None, after, cause));
        };
        if let Some(before) = findings_of(db, prior)? {
            return Ok(lint_transition(Some(&before), after, cause));
        }
        // A pruned failure proves only a fingerprint. Never invent its findings.
        let now = after.and_then(lint_fingerprint);
        if cause == LintCause::Config || now == prior.judged.as_ref().unwrap().fingerprint {
            return Ok(None);
        }
        let kind = match after {
            None => LintChangeKind::Removed,
            Some([]) => LintChangeKind::FailToPass,
            _ => LintChangeKind::FailChanged,
        };
        Ok(Some(LintChange {
            kind,
            added: after.unwrap_or_default().to_vec(),
            removed: vec![],
        }))
    }
    /// Called only in the short write phase, before replacing the result row.
    pub fn judge(
        &mut self,
        db: &LintStore,
        id: Id,
        result: Option<&LintResult>,
        mode: PassMode,
    ) -> Result<()> {
        let quiet = self.records.quiet.remove(&id);
        let cause = if quiet || mode != PassMode::Edit {
            LintCause::Config
        } else {
            LintCause::Edit
        };
        let check = self.check(id);
        if let Some(change) = self.change(db, id, result.map(|r| r.findings.as_slice()), cause)? {
            db.append(&[LintTransition {
                worktree_id: self.o.worktree_id.clone(),
                check: check.clone(),
                change,
                revision: self.source.revision,
                at: self.source.now,
            }])?;
            self.report.transitions += 1;
        }
        self.records.timeouts.remove(&id);
        if let Some(r) = result {
            let judged = LintJudged {
                key: r.key.clone(),
                outcome: r.outcome,
                fingerprint: r.fingerprint.clone(),
                blob: self.listed[&id].into(),
                revision: self.source.revision,
            };
            let state = self.state(id, r.outcome.into(), Some(judged), None);
            self.states.insert(id, state);
        } else {
            self.states.remove(&id);
            db.remove_states(&self.o.worktree_id, &[check])?;
        }
        Ok(())
    }
    pub fn hit(&mut self, db: &LintStore, id: Id, r: &LintResult, mode: PassMode) -> Result<()> {
        self.judge(db, id, Some(r), mode)?;
        db.use_result(&r.check, &r.key, self.source.now)?;
        self.report.hits += 1;
        Ok(())
    }
}
