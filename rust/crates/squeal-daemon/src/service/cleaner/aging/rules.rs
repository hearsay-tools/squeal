//! What is due, table by table, and how one page of its keys goes.
use super::super::removal::HOLD;
use rusqlite::{Result, Transaction, params_from_iter, types::Value as Cell};
use squeal_json::{Value, to_string};
use squeal_store::StoreKind::{self, Code, Lint, Main};
use std::time::Instant;

mod imports;
pub(super) use imports::IMPORTS;

/// Keys of one read.
pub(in super::super) const PAGE: usize = 512;

pub(super) type Key = Vec<Cell>;

pub(super) struct Rule {
    pub kind: StoreKind,
    pub table: &'static str,
    key: &'static str,
    /// Of one key, by searches only. ?1 is the cutoff, ?2 lists the newest
    /// imports or the worktrees named by states. The key starts at ?3.
    pub due: &'static str,
    /// In this order. One with a LIMIT comes again until it finds nothing.
    pub delete: &'static [&'static str],
}

// The same tests under the lock for ageing and size eviction.
macro_rules! unused {
    () => {
        "NOT EXISTS (SELECT 1 FROM test_file_keys k JOIN worktrees w ON w.id=k.worktree_id
            WHERE k.key=?3)"
    };
}
/// Test main membership before looking for a successor. With a join SQLite
/// searched every later result of the check, even for a non-main candidate.
/// The second IN seeks directly into results_by_worktree for each main id.
macro_rules! unprotected {
    () => {
        concat!(
            unused!(),
            "
        AND NOT EXISTS (SELECT 1 FROM results r WHERE r.key=?3
            AND r.worktree_id IN (SELECT id FROM worktrees WHERE is_main=1)
            AND NOT EXISTS (SELECT 1 FROM results n
                WHERE n.worktree_id IN (SELECT id FROM worktrees WHERE is_main=1)
                    AND n.check_id=r.check_id
                    AND (n.recorded_at,n.rowid)>(r.recorded_at,r.rowid)))"
        )
    };
}
pub(super) const UNUSED: &str = unused!();
pub(super) const UNPROTECTED: &str = unprotected!();

/// A set of results goes as a whole: a cut one reads as a pass.
pub(super) const RESULTS: Rule = Rule {
    kind: Main,
    table: "results",
    key: "key",
    due: concat!(
        "NOT EXISTS (SELECT 1 FROM results WHERE key=?3 AND recorded_at>=?1) AND ",
        unprotected!()
    ),
    delete: &["DELETE FROM results WHERE key=?3"],
};
pub(super) const TEXTS: Rule = Rule {
    kind: Main,
    table: "failure_texts",
    key: "id",
    due: "NOT EXISTS (SELECT 1 FROM results WHERE failure_id=?3)",
    delete: &["DELETE FROM failure_texts WHERE id=?3"],
};
/// The newest row stays, as readers take its number for a sign of change.
pub(super) const RUNS: Rule = Rule {
    kind: Main,
    table: "runs",
    key: "id",
    due: "NOT EXISTS (SELECT 1 FROM results WHERE run_id=?3)
        AND EXISTS (SELECT 1 FROM runs WHERE id=?3 AND coalesce(ended_at,started_at)<?1
            AND (end_state IS NOT NULL OR worktree_id NOT IN (SELECT id FROM worktrees))
            AND rowid<(SELECT max(rowid) FROM runs))",
    delete: &["DELETE FROM runs WHERE id=?3"],
};
pub(super) const CHECKPOINTS: Rule = Rule {
    kind: Main,
    table: "checkpoints",
    key: "id",
    due: "NOT EXISTS (SELECT 1 FROM runs WHERE checkpoint_id=?3)
        AND EXISTS (SELECT 1 FROM checkpoints c WHERE c.id=?3 AND coalesce(c.completed_at,c.started_at)<?1
            AND CASE WHEN c.worktree_id IN (SELECT id FROM worktrees)
                THEN c.end_state IS NOT NULL AND c.id IS NOT (SELECT x.id FROM checkpoints x
                    WHERE x.worktree_id=c.worktree_id AND x.end_state='completed'
                    ORDER BY x.completed_at DESC,x.rowid DESC LIMIT 1)
                ELSE 1 END)",
    delete: &["DELETE FROM checkpoints WHERE id=?3"],
};
/// The highest id stays in each store, so that no other check gets it.
pub(super) const CHECKS: Rule = Rule {
    kind: Main,
    table: "checks",
    key: "id",
    due: "NOT EXISTS (SELECT 1 FROM results WHERE check_id=?3)
        AND NOT EXISTS (SELECT 1 FROM consumer_views WHERE check_id=?3)
        AND NOT EXISTS (SELECT 1 FROM json_each(?2) w CROSS JOIN known_states s
            ON s.worktree_id=w.value AND s.check_id=?3)
        AND NOT EXISTS (SELECT 1 FROM json_each(?2) w CROSS JOIN transitions t
            ON t.worktree_id=w.value AND t.check_id=?3)
        AND EXISTS (SELECT 1 FROM checks WHERE id=?3 AND first_seen_at<?1)
        AND ?3<(SELECT max(id) FROM checks)",
    delete: &["DELETE FROM checks WHERE id=?3"],
};
pub(super) const COUNTS: Rule = Rule {
    kind: Code,
    table: "counts",
    key: "blob,language,counter_version",
    due: "NOT EXISTS (SELECT 1 FROM files WHERE blob=?3 AND language=?4 AND counter_version=?5)
        AND NOT EXISTS (SELECT 1 FROM states WHERE measure='complexity' AND blob=?3)
        AND EXISTS (SELECT 1 FROM counts WHERE blob=?3 AND language=?4 AND counter_version=?5
            AND counted_at<?1)",
    delete: &["DELETE FROM counts WHERE blob=?3 AND language=?4 AND counter_version=?5"],
};
pub(super) const COVERAGE: Rule = Rule {
    kind: Code,
    table: "coverage",
    key: "result_key,provider_version",
    due: "EXISTS (SELECT 1 FROM coverage WHERE result_key=?3 AND provider_version=?4 AND recorded_at<?1)",
    delete: &["DELETE FROM coverage WHERE result_key=?3 AND provider_version=?4"],
};
pub(super) const PARTS: Rule = Rule {
    kind: Code,
    table: "coverage_parts",
    key: "id",
    due: "EXISTS (SELECT 1 FROM coverage_parts WHERE id=?3 AND used_at<?1)",
    delete: &["DELETE FROM coverage_parts WHERE id=?3"],
};
pub(super) const CODE_CHECKS: Rule = Rule {
    kind: Code,
    table: "checks",
    key: "id",
    due: "NOT EXISTS (SELECT 1 FROM views WHERE check_id=?3)
        AND NOT EXISTS (SELECT 1 FROM json_each(?2) w CROSS JOIN states s
            ON s.worktree_id=w.value AND s.check_id=?3)
        AND NOT EXISTS (SELECT 1 FROM json_each(?2) w CROSS JOIN transitions t
            ON t.worktree_id=w.value AND t.check_id=?3)
        AND ?3<(SELECT max(id) FROM checks)",
    delete: &["DELETE FROM checks WHERE id=?3"],
};
pub(super) const LINT_RESULTS: Rule = Rule {
    kind: Lint,
    table: "results",
    key: "check_id,key",
    due: "NOT EXISTS (SELECT 1 FROM json_each(?2) w CROSS JOIN states s
            ON s.worktree_id=w.value AND s.check_id=?3 AND s.judged_key=?4)
        AND EXISTS (SELECT 1 FROM results WHERE check_id=?3 AND key=?4 AND used_at<?1)",
    delete: &["DELETE FROM results WHERE check_id=?3 AND key=?4"],
};
pub(super) const LINT_CHECKS: Rule = Rule {
    kind: Lint,
    due: "NOT EXISTS (SELECT 1 FROM results WHERE check_id=?3)
        AND NOT EXISTS (SELECT 1 FROM views WHERE check_id=?3)
        AND NOT EXISTS (SELECT 1 FROM json_each(?2) w CROSS JOIN states s
            ON s.worktree_id=w.value AND s.check_id=?3)
        AND NOT EXISTS (SELECT 1 FROM json_each(?2) w CROSS JOIN transitions t
            ON t.worktree_id=w.value AND t.check_id=?3)
        AND ?3<(SELECT max(id) FROM checks)",
    ..CODE_CHECKS
};

/// The worktrees that the states of a store name, with one search for each.
fn worktrees(tx: &Transaction<'_>, kind: StoreKind) -> Result<Cell> {
    let states = if kind == Main {
        "known_states"
    } else {
        "states"
    };
    let next = |table| format!("SELECT min(worktree_id) id FROM {table} WHERE worktree_id>w.id");
    let sql = format!(
        "WITH RECURSIVE w(id) AS (SELECT '' UNION ALL
            SELECT (SELECT min(id) FROM ({} UNION ALL {})) FROM w WHERE id IS NOT NULL)
        SELECT id FROM w WHERE id>''",
        next(states),
        next("transitions")
    );
    let ids = tx
        .prepare(&sql)?
        .query_map([], |r| r.get::<_, String>(0).map(Value::from))?
        .collect::<Result<_>>()?;
    Ok(to_string(&Value::Array(ids)).into())
}

impl Rule {
    fn binds(&self, tx: &Transaction<'_>, cutoff: i64) -> Result<Vec<Cell>> {
        let ids = if self.table == IMPORTS.table {
            imports::newest(tx)?
        } else {
            worktrees(tx, self.kind)?
        };
        Ok(vec![cutoff.into(), ids])
    }

    pub fn page(
        &self,
        tx: &Transaction<'_>,
        after: Option<&Key>,
        cutoff: i64,
        most: usize,
    ) -> Result<[Vec<Key>; 2]> {
        let (key, table) = (self.key, self.table);
        let marks = vec!["?"; key.split(',').count()].join(",");
        let from = after.map_or(String::new(), |_| format!("WHERE ({key})>({marks})"));
        let sql = format!("SELECT DISTINCT {key} FROM {table} {from} ORDER BY {key} LIMIT {most}");
        let mut keys = tx.prepare(&sql)?;
        let width = keys.column_count();
        let keys: Vec<Key> = keys
            .query_map(params_from_iter(after.into_iter().flatten()), |r| {
                (0..width).map(|i| r.get(i)).collect()
            })?
            .collect::<Result<_>>()?;
        let binds = self.binds(tx, cutoff)?;
        let mut ask = tx.prepare(&format!("SELECT ({})", self.due))?;
        let mut due = vec![];
        for key in &keys {
            if ask.query_row(params_from_iter(binds.iter().chain(key)), |r| r.get(0))? {
                due.push(key.clone());
            }
        }
        Ok([keys, due])
    }

    /// Keys done (through `most` rows) and runs whose logs can go after commit.
    pub fn take(
        &self,
        tx: &Transaction<'_>,
        keys: &[Key],
        cutoff: i64,
        most: usize,
    ) -> Result<(usize, Vec<String>)> {
        let mut logs = Vec::new();
        // Charge the import scan to the same budget as the first due check.
        let start = (self.table == IMPORTS.table).then(Instant::now);
        let mut binds = self.binds(tx, cutoff)?;
        let mut ask = tx.prepare(&format!("SELECT ({})", self.due))?;
        let mut delete = (self.delete.iter())
            .map(|sql| tx.prepare(sql))
            .collect::<Result<Vec<_>>>()?;
        let end = start.unwrap_or_else(Instant::now) + HOLD;
        let mut rows = 0;
        for (i, key) in keys.iter().enumerate() {
            if i > 0 && (rows >= most || Instant::now() >= end) {
                return Ok((i, logs));
            }
            if self.table == IMPORTS.table && binds[1] == Cell::Null {
                binds[1] = imports::newest(tx)?;
            }
            if !ask.query_row(params_from_iter(binds.iter().chain(key)), |r| r.get(0))? {
                continue;
            }
            for (sql, delete) in self.delete.iter().zip(&mut delete) {
                let all = binds.iter().chain(key).take(delete.parameter_count());
                let n = delete.execute(params_from_iter(all))?;
                rows += n;
                // A due primary cannot be in the five. An identity is not
                // ranked at all. Only unlinking identities can change the
                // five, so invalidate then and rank afresh before another
                // key, after the budget check. NULL itself admits no key.
                if n != 0 && *sql == imports::UNLINK {
                    binds[1] = Cell::Null;
                }
                if n != 0
                    && self.table == RUNS.table
                    && let Cell::Text(id) = &key[0]
                {
                    logs.push(id.clone());
                }
                if n > 0 && sql.contains("LIMIT") {
                    return Ok((i, logs));
                }
            }
        }
        Ok((keys.len(), logs))
    }
}

#[cfg(test)]
pub(super) const ALL: [&Rule; 12] = [
    &RESULTS,
    &TEXTS,
    &RUNS,
    &CHECKPOINTS,
    &CHECKS,
    &IMPORTS,
    &COUNTS,
    &COVERAGE,
    &PARTS,
    &CODE_CHECKS,
    &LINT_RESULTS,
    &LINT_CHECKS,
];
