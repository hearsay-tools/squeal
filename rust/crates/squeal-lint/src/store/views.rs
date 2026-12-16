use super::{LintStore, codec::*};
use crate::core::*;
use rusqlite::{Result, params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consumer {
    pub worktree_id: String,
    pub session_id: String,
    pub agent_id: String,
}
impl Consumer {
    pub fn keys(&self) -> [&str; 3] {
        [&self.worktree_id, &self.session_id, &self.agent_id]
    }
}
impl<C: super::LintConnection> LintStore<C> {
    pub fn views(&self, c: &Consumer) -> Result<Vec<LintViewEntry>> {
        self.db
            .prepare(
                "SELECT v.*, c.path, c.tool FROM views v JOIN checks c ON c.id=v.check_id WHERE
               v.worktree_id=? AND v.session_id=? AND v.agent_id=? AND v.outcome<>'pass'
               ORDER BY c.path, c.tool",
            )?
            .query_map(c.keys(), |r| {
                Ok(LintViewEntry {
                    check: check(r)?,
                    outcome: field(r, "outcome", LintOutcome::parse)?,
                    fingerprint: r.get("fingerprint")?,
                    told: field(r, "told", LintTold::parse)?,
                    told_at: r.get("told_at")?,
                })
            })?
            .collect()
    }
    pub fn write_views(&self, c: &Consumer, items: &[LintViewEntry]) -> Result<()> {
        self.transaction(|| {
            let mut stmt = self.db.prepare(
                "INSERT INTO views(worktree_id, session_id, agent_id, check_id, outcome,
               fingerprint, told, told_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON
               CONFLICT(worktree_id, session_id, agent_id, check_id) DO UPDATE SET
               outcome=excluded.outcome, fingerprint=excluded.fingerprint,
               told=excluded.told, told_at=excluded.told_at",
            )?;
            for v in items {
                stmt.execute(params![
                    c.worktree_id,
                    c.session_id,
                    c.agent_id,
                    self.ensure_check(&v.check)?,
                    v.outcome.as_str(),
                    v.fingerprint,
                    v.told.as_str(),
                    v.told_at
                ])?;
            }
            Ok(())
        })
    }
    pub fn remove_views(&self, c: &Consumer, checks: &[LintCheckId]) -> Result<()> {
        self.transaction(|| {
            let mut stmt = self.db.prepare(
                "DELETE FROM views WHERE worktree_id=? AND session_id=? AND agent_id=? AND check_id=?",
            )?;
            for check in checks {
                if let Some(id) = self.find_check(check)? {
                    stmt.execute((&c.worktree_id, &c.session_id, &c.agent_id, id))?;
                }
            }
            Ok(())
        })
    }
    pub fn clear_views(&self, c: &Consumer) -> Result<()> {
        self.db.execute(
            "DELETE FROM views WHERE worktree_id=? AND session_id=? AND agent_id=?",
            c.keys(),
        )?;
        Ok(())
    }
}
