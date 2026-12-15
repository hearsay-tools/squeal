//! Scan without a writer, recheck at most 256 keys under each write lock (017-42).
use super::{Consumer, LintStore, has_views_index};
use rusqlite::{Result, params_from_iter, types::Value as Param};
use squeal_json::{Value, to_string};
use std::time::{Duration, Instant};

#[derive(Default, Debug, PartialEq, Eq)]
pub struct LintPruneReport {
    pub worktrees_removed: usize,
    pub views_removed: usize,
    pub results_removed: usize,
    pub checks_removed: usize,
}
#[derive(Default, Clone)]
pub struct Live {
    /// Pairs of worktree id and root.
    pub worktrees: Vec<(String, String)>,
    pub consumers: Vec<Consumer>,
}
impl Live {
    fn contains(&self, id: &str) -> bool {
        self.worktrees.iter().any(|(i, _)| i == id)
    }
}
const TABLES: [(&str, &str); 3] = [
    ("states", "worktree_id,check_id"),
    ("views", "worktree_id,session_id,agent_id,check_id"),
    ("transitions", "worktree_id,check_id,id"),
];
const DEAD_META: &str = "key LIKE 'lint-%:%' AND substr(substr(key,instr(key,':')+1)||':',1,
    instr(substr(key,instr(key,':')+1)||':',':')-1) NOT IN (SELECT value FROM json_each(?))";
const DEAD_ROOT: &str = "key LIKE 'oxlint.cache:%' AND substr(key,instr(key,':')+1)
    NOT IN (SELECT value FROM json_each(?))";
const DEAD_VIEW: &str = "(worktree_id,session_id,agent_id) NOT IN
    (SELECT value->>0,value->>1,value->>2 FROM json_each(?))";
const UNUSED_RESULT: &str = "used_at < ? AND NOT EXISTS(SELECT 1 FROM states s
    WHERE s.worktree_id IN (SELECT value FROM json_each(?))
    AND s.check_id=results.check_id AND s.judged_key=results.key)";
const UNUSED_CHECK: &str = "NOT EXISTS(SELECT 1 FROM states s
    WHERE s.worktree_id IN (SELECT value FROM json_each(?)) AND s.check_id=checks.id)
    AND NOT EXISTS(SELECT 1 FROM transitions t
        WHERE t.worktree_id IN (SELECT value FROM json_each(?)) AND t.check_id=checks.id)
    AND NOT EXISTS(SELECT 1 FROM views v WHERE v.check_id=checks.id)
    AND NOT EXISTS(SELECT 1 FROM results r WHERE r.check_id=checks.id)";

fn list<T: Into<Value>>(v: Vec<T>) -> Param {
    to_string(&v.into()).into()
}

impl LintStore {
    fn ids(&self, table: &str) -> Result<Vec<String>> {
        self.db
            .prepare(&format!(
                "WITH RECURSIVE ids(id) AS (SELECT min(worktree_id) FROM {table} UNION ALL
               SELECT (SELECT min(worktree_id) FROM {table} WHERE worktree_id>ids.id) FROM
               ids WHERE id IS NOT NULL) SELECT id FROM ids WHERE id IS NOT NULL"
            ))?
            .query_map([], |r| r.get(0))?
            .collect()
    }
    pub fn prune(&self, now: i64, retention_days: i64, live: &Live) -> Result<LintPruneReport> {
        self.prune_slices(now, retention_days, || Ok(live.clone()), || {})
    }
    /// `relist` is a local snapshot, also consulted under lock. `pause` runs only outside it.
    pub fn prune_slices(
        &self,
        now: i64,
        retention_days: i64,
        mut relist: impl FnMut() -> Result<Live>,
        mut pause: impl FnMut(),
    ) -> Result<LintPruneReport> {
        let live = relist()?;
        let dead = self.read(|| {
            let mut ids = std::collections::BTreeSet::new();
            for (table, _) in TABLES {
                ids.extend(self.ids(table)?.into_iter().filter(|id| !live.contains(id)));
            }
            Ok(ids)
        })?;
        for id in &dead {
            for (table, keys) in TABLES {
                self.delete_keys(
                    table,
                    keys,
                    "worktree_id=? AND ?=1",
                    || {
                        Ok(vec![
                            id.clone().into(),
                            i64::from(!relist()?.contains(id)).into(),
                        ])
                    },
                    &mut pause,
                )?;
            }
        }
        let live = relist()?;
        let worktrees_removed = dead.iter().filter(|id| !live.contains(id)).count();
        for (predicate, roots) in [(DEAD_META, false), (DEAD_ROOT, true)] {
            self.delete_keys(
                "meta",
                "key",
                predicate,
                || {
                    Ok(vec![list(
                        relist()?
                            .worktrees
                            .into_iter()
                            .map(|(id, root)| if roots { root } else { id })
                            .collect(),
                    )])
                },
                &mut pause,
            )?;
        }
        let views_removed = self.delete_keys(
            "views",
            TABLES[1].1,
            DEAD_VIEW,
            || {
                Ok(vec![list(
                    relist()?
                        .consumers
                        .iter()
                        .map(|c| c.keys().to_vec())
                        .collect(),
                )])
            },
            &mut pause,
        )?;
        let cutoff = now.saturating_sub(retention_days.saturating_mul(86400000));
        let results_removed = self.delete_keys(
            "results",
            "check_id,key",
            UNUSED_RESULT,
            || Ok(vec![cutoff.into(), list(self.ids("states")?)]),
            &mut pause,
        )?;
        let checks_removed = if has_views_index(&self.db)? {
            self.delete_keys(
                "checks",
                "id",
                UNUSED_CHECK,
                || {
                    Ok(vec![
                        list(self.ids("states")?),
                        list(self.ids("transitions")?),
                    ])
                },
                &mut pause,
            )?
        } else {
            0
        };
        self.vacuum(&mut pause)?;
        Ok(LintPruneReport {
            worktrees_removed,
            views_removed,
            results_removed,
            checks_removed,
        })
    }
    fn delete_keys(
        &self,
        table: &str,
        keys: &str,
        predicate: &str,
        mut params: impl FnMut() -> Result<Vec<Param>>,
        pause: &mut impl FnMut(),
    ) -> Result<usize> {
        let count = keys.split(',').count();
        let marks = vec!["?"; count].join(",");
        let delete = format!("DELETE FROM {table} WHERE ({keys})=({marks}) AND ({predicate})");
        let mut last = vec![];
        let mut removed = 0;
        let search = params()?;
        loop {
            let after = if last.is_empty() {
                String::new()
            } else {
                format!("({keys})>({marks}) AND ")
            };
            let sql = format!(
                "SELECT {keys} FROM {table} WHERE {after}({predicate}) ORDER BY {keys} LIMIT 256"
            );
            let rows = self
                .db
                .prepare(&sql)?
                .query_map(params_from_iter(last.iter().chain(&search)), |r| {
                    (0..count)
                        .map(|i| r.get::<_, Param>(i))
                        .collect::<Result<Vec<_>>>()
                })?
                .collect::<Result<Vec<_>>>()?;
            let Some(end) = rows.last() else { break };
            last = end.clone();
            pause();
            removed += self.transaction(|| {
                let recheck = params()?;
                let mut stmt = self.db.prepare(&delete)?;
                let mut n = 0;
                for row in &rows {
                    n += stmt.execute(params_from_iter(row.iter().chain(&recheck)))?;
                }
                Ok(n)
            })?;
            pause();
            if rows.len() < 256 {
                break;
            }
        }
        Ok(removed)
    }
    fn vacuum(&self, pause: &mut impl FnMut()) -> Result<()> {
        let free = || {
            self.db
                .pragma_query_value(None, "freelist_count", |r| r.get::<_, i64>(0))
        };
        let mut left = free()?;
        while left > 0 {
            let before = left;
            let auto = self
                .db
                .pragma_query_value(None, "wal_autocheckpoint", |r| r.get::<_, i64>(0))?;
            self.db.pragma_update(None, "wal_autocheckpoint", 0)?;
            let step = self.transaction(|| {
                let start = Instant::now();
                loop {
                    self.db.execute_batch("PRAGMA incremental_vacuum(8)")?;
                    let n = free()?;
                    if n >= left {
                        break;
                    }
                    left = n;
                    if n == 0 || start.elapsed() >= Duration::from_millis(100) {
                        break;
                    }
                }
                Ok(())
            });
            self.db.pragma_update(None, "wal_autocheckpoint", auto)?;
            step?;
            if left >= before {
                break;
            }
            pause();
            self.db.execute_batch("PRAGMA wal_checkpoint(PASSIVE)")?;
            pause();
        }
        Ok(())
    }
}
