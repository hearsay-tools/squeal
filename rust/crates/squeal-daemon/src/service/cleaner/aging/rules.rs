//! What is due, table by table, and how one page of its keys goes.
use super::super::removal::HOLD;
use rusqlite::{Result, Transaction, params_from_iter, types::Value as Cell};
use squeal_json::{Value, to_string};
use squeal_store::StoreKind::{self, Code, Lint, Main};
use std::time::Instant;

/// Keys of one read.
pub(in super::super) const PAGE: usize = 512;

pub(super) type Key = Vec<Cell>;

pub(super) struct Rule {
    pub kind: StoreKind,
    pub table: &'static str,
    key: &'static str,
    /// Of one key, by searches only. ?1 is the cutoff, ?2 lists the worktrees
    /// that the states of this store name, the key starts at ?3.
    pub due: &'static str,
    /// In this order. One with a LIMIT comes again until it finds nothing.
    pub delete: &'static [&'static str],
}

/// A set of results goes as a whole: a cut one reads as a pass.
/// Test main membership before looking for a successor. With a join SQLite
/// searched every later result of the check, even for a non-main candidate.
/// The second IN seeks directly into results_by_worktree for each main id.
pub(super) const RESULTS: Rule = Rule {
    kind: Main,
    table: "results",
    key: "key",
    due: "NOT EXISTS (SELECT 1 FROM results WHERE key=?3 AND recorded_at>=?1)
        AND NOT EXISTS (SELECT 1 FROM test_file_keys k JOIN worktrees w ON w.id=k.worktree_id
            WHERE k.key=?3)
        AND NOT EXISTS (SELECT 1 FROM results r WHERE r.key=?3
            AND r.worktree_id IN (SELECT id FROM worktrees WHERE is_main=1)
            AND NOT EXISTS (SELECT 1 FROM results n
                WHERE n.worktree_id IN (SELECT id FROM worktrees WHERE is_main=1)
                    AND n.check_id=r.check_id
                    AND (n.recorded_at,n.rowid)>(r.recorded_at,r.rowid)))",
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
/// An import with its further identities, when nothing took a result from it
/// and it is not among the newest 5 (`src/core/store/prune-imports.ts`).
pub(super) const IMPORTS: Rule = Rule {
    kind: Main,
    table: "imports",
    key: "id",
    due: "WITH p(id) AS (SELECT coalesce((SELECT import_id FROM import_identities WHERE id=?3),?3)),
        g(id) AS (SELECT id FROM p UNION SELECT i.id FROM p JOIN import_identities i ON i.import_id=p.id)
        SELECT EXISTS (SELECT 1 FROM p JOIN imports i ON i.id=p.id AND i.imported_at<?1)
        AND (SELECT id FROM p) NOT IN (SELECT id FROM imports
            WHERE id NOT IN (SELECT id FROM import_identities) ORDER BY imported_at DESC,id LIMIT 5)
        AND NOT EXISTS (SELECT 1 FROM p JOIN meta m ON m.key='importing:'||p.id
            WHERE CAST(m.value AS INTEGER)>=?1)
        AND NOT EXISTS (SELECT 1 FROM g JOIN results r ON r.worktree_id='import:'||g.id)
        AND NOT EXISTS (SELECT 1 FROM g JOIN known_states k ON k.origin_worktree='import:'||g.id
            WHERE k.origin_worktree GLOB 'import:*' AND k.worktree_id IN (SELECT id FROM worktrees))
        AND NOT EXISTS (SELECT 1 FROM g CROSS JOIN worktrees w JOIN import_rekeys r
            ON r.worktree_id=w.id AND r.import_id=g.id)",
    delete: &[
        "DELETE FROM import_files WHERE import_id=?3 AND (project,path) IN
            (SELECT project,path FROM import_files WHERE import_id=?3 LIMIT 256)",
        "DELETE FROM import_exported_files WHERE import_id=?3 AND (project,path) IN
            (SELECT project,path FROM import_exported_files WHERE import_id=?3 LIMIT 256)",
        "DELETE FROM import_identities WHERE import_id=?3",
        "DELETE FROM meta WHERE key='importing:'||?3",
        "DELETE FROM imports WHERE id=?3",
    ],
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
        Ok(vec![cutoff.into(), worktrees(tx, self.kind)?])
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

    /// How many of the keys are done. It ends with the key that reaches `most` rows.
    pub fn take(
        &self,
        tx: &Transaction<'_>,
        keys: &[Key],
        cutoff: i64,
        most: usize,
    ) -> Result<usize> {
        let binds = self.binds(tx, cutoff)?;
        let mut ask = tx.prepare(&format!("SELECT ({})", self.due))?;
        let mut delete = (self.delete.iter())
            .map(|sql| tx.prepare(sql))
            .collect::<Result<Vec<_>>>()?;
        let (end, mut rows) = (Instant::now() + HOLD, 0);
        for (i, key) in keys.iter().enumerate() {
            if i > 0 && (rows >= most || Instant::now() >= end) {
                return Ok(i);
            }
            let binds: Vec<_> = binds.iter().chain(key).collect();
            if !ask.query_row(params_from_iter(&binds), |r| r.get(0))? {
                continue;
            }
            for (sql, delete) in self.delete.iter().zip(&mut delete) {
                let all = binds.iter().take(delete.parameter_count());
                let n = delete.execute(params_from_iter(all))?;
                rows += n;
                if n > 0 && sql.contains("LIMIT") {
                    return Ok(i);
                }
            }
        }
        Ok(keys.len())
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

pub(super) const BEFORE: Rule = Rule {
    kind: Main,
    table: "results",
    key: "key",
    due: "NOT EXISTS (SELECT 1 FROM results WHERE key=?3 AND recorded_at>=?1)
        AND NOT EXISTS (SELECT 1 FROM test_file_keys k JOIN worktrees w ON w.id=k.worktree_id
            WHERE k.key=?3)
        AND NOT EXISTS (SELECT 1 FROM results r JOIN worktrees m ON m.id=r.worktree_id AND m.is_main=1
            WHERE r.key=?3 AND NOT EXISTS (SELECT 1 FROM worktrees o JOIN results n ON n.worktree_id=o.id
                WHERE o.is_main=1 AND n.check_id=r.check_id
                    AND (n.recorded_at,n.rowid)>(r.recorded_at,r.rowid)))",
    delete: &["DELETE FROM results WHERE key=?3"],
};
