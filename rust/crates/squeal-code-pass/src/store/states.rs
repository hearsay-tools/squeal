//! Check identities, state and last body edit. Upserts deliberately preserve edit markers.
use super::{CodeCheck, CodeState, Measure, Outcome, Store};
use rusqlite::{Error, OptionalExtension, Result, Row, params};
use std::collections::HashSet;

pub(super) fn measure(text: String) -> Result<Measure> {
    [Measure::Complexity, Measure::Crap, Measure::Uncovered]
        .into_iter()
        .find(|m| m.as_str() == text)
        .ok_or(Error::InvalidParameterName(text))
}
pub(super) fn outcome(text: String) -> Result<Outcome> {
    [
        Outcome::Pass,
        Outcome::Fail,
        Outcome::Unknown,
        Outcome::Pending,
    ]
    .into_iter()
    .find(|o| o.as_str() == text)
    .ok_or(Error::InvalidParameterName(text))
}
pub(super) fn check(r: &Row) -> Result<CodeCheck> {
    Ok(CodeCheck {
        path: r.get("path")?,
        qualified_name: r.get("qualified_name")?,
        occurrence: r.get("occurrence")?,
    })
}
fn state(r: &Row) -> Result<CodeState> {
    Ok(CodeState {
        check: check(r)?,
        measure: measure(r.get("measure")?)?,
        outcome: outcome(r.get("outcome")?)?,
        value: r.get("value")?,
        threshold: r.get("threshold")?,
        counted_at: r.get("counted_at")?,
        blob: r.get("blob")?,
        changed_at: r.get("changed_at")?,
    })
}

impl<C: super::Database> Store<C> {
    pub fn check_id(&self, c: &CodeCheck) -> Result<Option<i64>> {
        self.db
            .query_cached(
                "SELECT id FROM checks WHERE path=? AND qualified_name=? AND occurrence=?",
                params![c.path, c.qualified_name, c.occurrence],
                |r| r.get(0),
            )
            .optional()
    }
    pub(super) fn ensure(&self, c: &CodeCheck) -> Result<i64> {
        let sql =
            "INSERT INTO checks(path, qualified_name, occurrence) VALUES (?,?,?) ON CONFLICT DO
            NOTHING";
        if let Some(id) = self.check_id(c)? {
            return Ok(id);
        }
        self.db
            .execute_cached(sql, params![c.path, c.qualified_name, c.occurrence])?;
        self.check_id(c)?.ok_or(Error::QueryReturnedNoRows)
    }
    pub fn states(&self, w: &str, path: &str) -> Result<Vec<CodeState>> {
        self.states_with_edits(w, path, |_, _| {})
    }
    /// Paths with a function that fails a coverage measure.
    pub(crate) fn failing(&self, w: &str) -> Result<HashSet<String>> {
        let sql = "SELECT DISTINCT c.path FROM states s CROSS JOIN checks c ON c.id=s.check_id
            WHERE s.worktree_id=? AND s.measure IN ('crap','uncovered') AND s.outcome='fail'";
        self.db
            .statement(sql, |stmt| stmt.query_map([w], |row| row.get(0))?.collect())
    }
    pub(crate) fn states_with_edits(
        &self,
        w: &str,
        path: &str,
        mut edit: impl FnMut(&CodeCheck, i64),
    ) -> Result<Vec<CodeState>> {
        let sql =
            "SELECT s.*, c.path, c.qualified_name, c.occurrence FROM checks c CROSS JOIN states s
            ON c.id=s.check_id WHERE c.path=? AND s.worktree_id=? ORDER BY c.qualified_name,
            c.occurrence, s.measure";
        self.db.statement(sql, |stmt| {
            stmt.query_map([path, w], |row| {
                let s = state(row)?;
                if s.measure == Measure::Complexity
                    && row.get::<_, Option<i64>>("edited_at")?.is_some()
                {
                    edit(&s.check, row.get("edited_revision")?);
                }
                Ok(s)
            })?
            .collect()
        })
    }
    pub fn put_state(&self, w: &str, s: &CodeState) -> Result<()> {
        let sql = "INSERT INTO states(worktree_id, check_id, measure, outcome, value, threshold,
            counted_at, blob, changed_at) VALUES (?,?,?,?,?,?,?,?,?) ON CONFLICT(worktree_id,
            check_id, measure) DO UPDATE SET outcome=excluded.outcome, value=excluded.value,
            threshold=excluded.threshold, counted_at=excluded.counted_at, blob=excluded.blob,
            changed_at=excluded.changed_at";
        self.db.execute_cached(
            sql,
            params![
                w,
                self.ensure(&s.check)?,
                s.measure.as_str(),
                s.outcome.as_str(),
                s.value,
                s.threshold,
                s.counted_at,
                s.blob,
                s.changed_at
            ],
        )?;
        Ok(())
    }
    pub fn edit(&self, w: &str, c: &CodeCheck, m: Measure) -> Result<Option<(i64, i64)>> {
        let sql =
            "SELECT edited_revision, edited_at FROM states WHERE worktree_id=? AND check_id=? AND
            measure=? AND edited_at IS NOT NULL";
        self.db
            .query_cached(sql, params![w, self.check_id(c)?, m.as_str()], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
    }
    pub fn mark_edit(&self, w: &str, c: &CodeCheck, m: Measure, rev: i64, at: i64) -> Result<()> {
        let sql =
            "UPDATE states SET edited_revision=?, edited_at=? WHERE worktree_id=? AND check_id=?
            AND measure=?";
        self.db
            .execute_cached(sql, params![rev, at, w, self.check_id(c)?, m.as_str()])?;
        Ok(())
    }
    pub fn remove_states(&self, w: &str, c: &CodeCheck) -> Result<()> {
        self.db.execute_cached(
            "DELETE FROM states WHERE worktree_id=? AND check_id=?",
            params![w, self.check_id(c)?],
        )?;
        Ok(())
    }
    pub fn remove_measure(&self, w: &str, m: Measure, path: Option<&str>) -> Result<()> {
        if let Some(path) = path {
            self.db.execute_cached(
                "DELETE FROM states WHERE worktree_id=? AND measure=? AND check_id IN
                (SELECT id FROM checks WHERE path=?)",
                [w, m.as_str(), path],
            )?;
        } else {
            self.db.execute_cached(
                "DELETE FROM states WHERE worktree_id=? AND measure=?",
                [w, m.as_str()],
            )?;
        }
        Ok(())
    }
    pub(crate) fn move_check(&self, w: &str, from: &CodeCheck, to: &CodeCheck) -> Result<()> {
        let Some(old) = self.check_id(from)? else {
            return Ok(());
        };
        let new = self.ensure(to)?;
        for sql in [
            "UPDATE OR REPLACE states SET check_id=? WHERE worktree_id=? AND check_id=?",
            "UPDATE OR REPLACE views SET check_id=? WHERE worktree_id=? AND check_id=?",
        ] {
            self.db.execute_cached(sql, params![new, w, old])?;
        }
        self.db.execute_cached(
            "DELETE FROM transitions WHERE worktree_id=? AND check_id=?",
            params![w, new],
        )?;
        self.db.execute_cached(
            "UPDATE transitions SET check_id=? WHERE worktree_id=? AND check_id=?",
            params![new, w, old],
        )?;
        Ok(())
    }
    // The worktree id is part of every WITHOUT ROWID primary and secondary
    // key. Copy in key order; an UPDATE would also delete every staged key
    // under the publish lock. Preserve any edit not superseded this round.
    pub(crate) fn adopt_states(&self, w: &str, staged: &str) -> Result<usize> {
        let sql = "INSERT INTO states(worktree_id, check_id, measure, outcome, value, threshold,
            counted_at, blob, changed_at, edited_revision, edited_at) SELECT ?,
            check_id, measure, outcome, value, threshold, counted_at, blob, changed_at,
            edited_revision, edited_at FROM states WHERE worktree_id=?
            ON CONFLICT(worktree_id, check_id, measure) DO UPDATE SET outcome=excluded.outcome,
            value=excluded.value, threshold=excluded.threshold, counted_at=excluded.counted_at,
            blob=excluded.blob, changed_at=excluded.changed_at,
            edited_revision=coalesce(excluded.edited_revision, states.edited_revision),
            edited_at=coalesce(excluded.edited_at, states.edited_at)";
        self.db.execute(sql, [w, staged])
    }
}
