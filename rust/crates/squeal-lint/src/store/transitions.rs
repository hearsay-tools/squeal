use super::{LintStore, codec::*};
use crate::core::*;
use rusqlite::{Result, Row, params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintTransitionRecord {
    pub id: i64,
    pub transition: LintTransition,
}

const SELECT: &str = "SELECT t.*,c.path,c.tool FROM transitions t JOIN checks c ON c.id=t.check_id";
fn transition(r: &Row<'_>) -> Result<LintTransition> {
    Ok(LintTransition {
        worktree_id: r.get("worktree_id")?,
        check: check(r)?,
        change: LintChange {
            kind: field(r, "kind", LintChangeKind::parse)?,
            added: decode(r, "added")?,
            removed: decode(r, "removed")?,
        },
        revision: r.get("revision")?,
        at: r.get("at")?,
    })
}
fn record(r: &Row<'_>) -> Result<LintTransitionRecord> {
    Ok(LintTransitionRecord {
        id: r.get("id")?,
        transition: transition(r)?,
    })
}
impl<C: super::LintConnection> LintStore<C> {
    pub fn append(&self, items: &[LintTransition]) -> Result<()> {
        self.transaction(|| {
            for t in items {
                self.append_encoded(t, &encode(&t.change.added), &encode(&t.change.removed))?;
            }
            Ok(())
        })
    }
    pub(super) fn append_encoded(
        &self,
        t: &LintTransition,
        added: &str,
        removed: &str,
    ) -> Result<()> {
        let mut stmt = self.db.prepare(
            "INSERT INTO transitions(worktree_id, check_id, kind, added, removed, revision,
               at) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )?;
        stmt.execute(params![
            t.worktree_id,
            self.ensure_check(&t.check)?,
            t.change.kind.as_str(),
            added,
            removed,
            t.revision,
            t.at
        ])?;
        Ok(())
    }
    pub fn history(&self, worktree: &str, check: &LintCheckId) -> Result<Vec<LintTransition>> {
        self.db
            .prepare(&format!(
                "{SELECT} WHERE t.worktree_id=? AND t.check_id=? ORDER BY t.id"
            ))?
            .query_map((worktree, self.find_check(check)?), transition)?
            .collect()
    }
    pub fn after(&self, worktree: &str, id: i64) -> Result<Vec<LintTransitionRecord>> {
        self.db
            .prepare(&format!(
                "{SELECT} WHERE t.worktree_id=? AND t.id>? ORDER BY t.id"
            ))?
            .query_map((worktree, id), record)?
            .collect()
    }
    pub fn latest(&self, worktree: &str) -> Result<Vec<LintTransitionRecord>> {
        self.db
            .prepare(&format!(
                "{SELECT} WHERE t.id IN (SELECT max(id) FROM transitions
                 WHERE worktree_id=? GROUP BY check_id) ORDER BY t.id"
            ))?
            .query_map([worktree], record)?
            .collect()
    }
    pub fn last_id(&self, worktree: &str) -> Result<i64> {
        self.db.query_row(
            "SELECT coalesce(max(id),0) FROM transitions WHERE worktree_id=?",
            [worktree],
            |r| r.get(0),
        )
    }
}
