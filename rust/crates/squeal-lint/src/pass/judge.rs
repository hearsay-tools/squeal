//! A pending or unknown judgment preserves the last comparable result, not a pass.
use super::*;
use crate::surface::findings_of;

// A cold rekey can visit the whole worktree. Release the reader between
// groups of point lookups rather than pinning the WAL for the entire walk.
const LOOKUPS_PER_SNAPSHOT: usize = 256;

#[derive(Default)]
pub(super) struct Judgments {
    pub batch: LintBatch,
    before: HashMap<Id, Vec<LintFinding>>,
}
impl Round<'_> {
    /// A pruned failure stays absent, not an empty set of findings.
    pub fn judgments(&self, ids: impl Iterator<Item = Id>) -> Result<Judgments> {
        let prior: Vec<_> = ids
            .filter_map(|id| {
                let state = self.states.get(&id)?;
                (state.judged.as_ref()?.outcome == JudgedOutcome::Fail).then_some((id, state))
            })
            .collect();
        let mut judgments = Judgments::default();
        for group in prior.chunks(LOOKUPS_PER_SNAPSHOT) {
            self.store.read(|db| {
                for &(id, state) in group {
                    if let Some(findings) = findings_of(db, state)? {
                        judgments.before.insert(id, findings);
                    }
                }
                Ok(())
            })?;
        }
        Ok(judgments)
    }
    pub fn hits(&self, ids: &[Id], keys: &Keys) -> Result<HashMap<Id, LintResult>> {
        let mut hits = HashMap::new();
        for group in ids.chunks(LOOKUPS_PER_SNAPSHOT) {
            self.store.read(|db| {
                for &id in group {
                    if let Some(key) = keys.keys.get(&id)
                        && let Some(result) = db.result(&self.check(id), key)?
                    {
                        hits.insert(id, result);
                    }
                }
                Ok(())
            })?;
        }
        Ok(hits)
    }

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
        writes: &Judgments,
        id: Id,
        after: Option<&[LintFinding]>,
        cause: LintCause,
    ) -> Option<LintChange> {
        let Some(prior) = self.states.get(&id).and_then(|s| s.judged.as_ref()) else {
            return lint_transition(None, after, cause);
        };
        if prior.outcome == JudgedOutcome::Pass {
            return lint_transition(Some(&[]), after, cause);
        }
        if let Some(before) = writes.before.get(&id) {
            return lint_transition(Some(before), after, cause);
        }
        // A pruned failure proves only a fingerprint. Never invent its findings.
        let now = after.and_then(lint_fingerprint);
        if cause == LintCause::Config || now == prior.fingerprint {
            return None;
        }
        let kind = match after {
            None => LintChangeKind::Removed,
            Some([]) => LintChangeKind::FailToPass,
            _ => LintChangeKind::FailChanged,
        };
        Some(LintChange {
            kind,
            added: after.unwrap_or_default().to_vec(),
            removed: vec![],
        })
    }
    pub fn judge(
        &mut self,
        writes: &mut Judgments,
        id: Id,
        result: Option<&LintResult>,
        mode: PassMode,
    ) {
        let quiet = self.records.quiet.remove(&id);
        let cause = if quiet || mode != PassMode::Edit {
            LintCause::Config
        } else {
            LintCause::Edit
        };
        let check = self.check(id);
        if let Some(change) = self.change(writes, id, result.map(|r| r.findings.as_slice()), cause)
        {
            writes.batch.append(LintTransition {
                worktree_id: self.o.worktree_id.clone(),
                check: check.clone(),
                change,
                revision: self.source.revision,
                at: self.source.now,
            });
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
            writes.batch.remove(&self.o.worktree_id, vec![check]);
        }
    }
    pub fn hit(&mut self, writes: &mut Judgments, id: Id, r: &LintResult, mode: PassMode) {
        self.judge(writes, id, Some(r), mode);
        writes.batch.touch(r, self.source.now);
        self.report.hits += 1;
    }
}
