use super::{LintStore, codec::*};
use crate::core::*;
use rusqlite::{OptionalExtension, Result, Row, params};

#[derive(Default)]
pub struct LintStateFilter<'a> {
    pub paths: Option<&'a [String]>,
    pub outcome: Option<LintOutcome>,
    pub tool: Option<LintTool>,
}

impl<C: super::LintConnection> LintStore<C> {
    pub fn result(&self, id: &LintCheckId, key: &str) -> Result<Option<LintResult>> {
        self.db
            .prepare(
                "SELECT r.*,  c.path, c.tool FROM checks c JOIN results r ON r.check_id=c.id
               WHERE c.path=? AND c.tool=? AND r.key=?",
            )?
            .query_row((&id.path, id.tool.as_str(), key), |r| {
                Ok(LintResult {
                    check: check(r)?,
                    key: r.get("key")?,
                    outcome: field(r, "outcome", JudgedOutcome::parse)?,
                    findings: decode(r, "findings")?,
                    fingerprint: r.get("fingerprint")?,
                    tool_version: r.get("tool_version")?,
                    linted_at: r.get("linted_at")?,
                })
            })
            .optional()
    }
    pub fn put_result(&self, r: &LintResult, at: i64) -> Result<()> {
        let findings = encode(&r.findings);
        self.transaction(|| self.put_encoded(r, &findings, at))
    }
    pub(super) fn put_encoded(&self, r: &LintResult, findings: &str, at: i64) -> Result<()> {
        self.db
            .prepare(
                "INSERT INTO results(check_id, key, outcome, findings, fingerprint,
               tool_version, linted_at, used_at) VALUES(?, ?, ?, ?, ?, ?, ?, ?) ON
               CONFLICT(check_id, key) DO UPDATE SET outcome=excluded.outcome,
               findings=excluded.findings,  fingerprint=excluded.fingerprint,
               tool_version=excluded.tool_version,  linted_at=excluded.linted_at,
               used_at=excluded.used_at",
            )?
            .execute(params![
                self.ensure_check(&r.check)?,
                r.key,
                r.outcome.as_str(),
                findings,
                r.fingerprint,
                r.tool_version,
                r.linted_at,
                at
            ])?;
        Ok(())
    }
    pub fn use_result(&self, check: &LintCheckId, key: &str, at: i64) -> Result<()> {
        if let Some(id) = self.find_check(check)? {
            self.db
                .prepare("UPDATE results SET used_at=? WHERE check_id=? AND key=?")?
                .execute((at, id, key))?;
        }
        Ok(())
    }
    pub fn states(
        &self,
        worktree: &str,
        filter: LintStateFilter<'_>,
    ) -> Result<Vec<LintKnownState>> {
        let from = if filter.paths.is_some() {
            "(SELECT DISTINCT value FROM json_each(?4)) p
                CROSS JOIN checks c ON c.path=p.value
                CROSS JOIN states s ON s.worktree_id=?1 AND s.check_id=c.id WHERE true"
        } else {
            "states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=?1"
        };
        let sql = format!(
            "SELECT s.*,  c.path, c.tool FROM {from} AND (?2 IS NULL OR s.outcome=?2) AND
               (?3 IS NULL OR c.tool=?3) ORDER BY c.path, c.tool"
        );
        let mut stmt = self.db.prepare(&sql)?;
        let outcome = filter.outcome.map(LintOutcome::as_str);
        let tool = filter.tool.map(LintTool::as_str);
        if let Some(paths) = filter.paths {
            stmt.query_map(
                (
                    worktree,
                    outcome,
                    tool,
                    squeal_json::to_string(&paths.into()),
                ),
                state,
            )?
            .collect()
        } else {
            stmt.query_map((worktree, outcome, tool), state)?.collect()
        }
    }
    pub fn upsert_states(&self, states: &[LintKnownState]) -> Result<()> {
        self.transaction(|| {
            let mut stmt = self.db.prepare(
                "INSERT INTO states(worktree_id, check_id, outcome, judged_key, judged_outcome,
               judged_fingerprint, judged_blob, judged_revision, stale, reason, changed_at)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(worktree_id, check_id) DO
               UPDATE SET outcome=excluded.outcome, judged_key=excluded.judged_key,
               judged_outcome=excluded.judged_outcome,
               judged_fingerprint=excluded.judged_fingerprint,
               judged_blob=excluded.judged_blob, judged_revision=excluded.judged_revision,
               stale=excluded.stale, reason=excluded.reason, changed_at=excluded.changed_at",
            )?;
            for s in states {
                let j = s.judged.as_ref();
                stmt.execute(params![
                    s.worktree_id,
                    self.ensure_check(&s.check)?,
                    s.outcome.as_str(),
                    j.map(|j| &j.key),
                    j.map(|j| j.outcome.as_str()),
                    j.and_then(|j| j.fingerprint.as_ref()),
                    j.map(|j| &j.blob),
                    j.map(|j| j.revision),
                    s.stale,
                    s.reason,
                    s.changed_at
                ])?;
            }
            Ok(())
        })
    }
    pub fn remove_states(&self, worktree: &str, checks: &[LintCheckId]) -> Result<()> {
        self.transaction(|| {
            let mut stmt = self
                .db
                .prepare("DELETE FROM states WHERE worktree_id=? AND check_id=?")?;
            for check in checks {
                if let Some(id) = self.find_check(check)? {
                    stmt.execute((worktree, id))?;
                }
            }
            Ok(())
        })
    }
}
fn state(r: &Row<'_>) -> Result<LintKnownState> {
    let judged = match (
        r.get::<_, Option<String>>("judged_outcome")?,
        r.get("judged_revision")?,
    ) {
        (Some(_), Some(revision)) => Some(LintJudged {
            key: r.get("judged_key")?,
            outcome: field(r, "judged_outcome", JudgedOutcome::parse)?,
            fingerprint: r.get("judged_fingerprint")?,
            blob: r.get("judged_blob")?,
            revision,
        }),
        _ => None,
    };
    Ok(LintKnownState {
        worktree_id: r.get("worktree_id")?,
        check: check(r)?,
        outcome: field(r, "outcome", LintOutcome::parse)?,
        judged,
        stale: r.get("stale")?,
        reason: r.get("reason")?,
        changed_at: r.get("changed_at")?,
    })
}
