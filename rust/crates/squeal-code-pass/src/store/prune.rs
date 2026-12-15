//! Keep live and staged worktrees, referenced counts and all parts of retained records.
use super::{COVERAGE_RECORD_VERSION, Store, parts};
use rusqlite::{Result, params};
use squeal_json::{Value, array, to_string};
use squeal_store::repos::Consumer;
use std::collections::HashSet;

pub struct Prune<'a> {
    pub worktrees: &'a [&'a str],
    pub consumers: &'a [Consumer],
    /// If supplied, main-store result keys replace the age test for coverage.
    pub result_keys: Option<&'a [&'a str]>,
    pub cutoff: i64,
}
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Removed {
    pub worktrees: usize,
    pub views: usize,
    pub counts: usize,
    pub checks: usize,
    pub coverage: usize,
    pub parts: usize,
}

impl Store {
    pub fn prune(&self, options: Prune<'_>) -> Result<Removed> {
        let live = to_string(&Value::from(options.worktrees));
        let consumers = to_string(&Value::Array(
            options
                .consumers
                .iter()
                .map(|c| array![&c.worktree_id, &c.session_id, &c.agent_id])
                .collect(),
        ));
        let kept = options
            .result_keys
            .map(|keys| to_string(&Value::from(keys)));
        let mut removed = Removed::default();
        let dead = self
            .db
            .prepare(
                "SELECT worktree_id FROM files UNION SELECT worktree_id FROM states
            UNION SELECT worktree_id FROM transitions UNION SELECT worktree_id FROM views",
            )?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>>>()?;
        for w in dead {
            if options
                .worktrees
                .contains(&w.strip_suffix(" recount").unwrap_or(&w))
            {
                continue;
            }
            for table in ["files", "states", "views", "transitions"] {
                self.db
                    .execute(&format!("DELETE FROM {table} WHERE worktree_id=?"), [&w])?;
            }
            removed.worktrees += 1;
        }
        let sql = "DELETE FROM meta WHERE key LIKE 'coverage:%' AND             substr(key, 10,
            instr(substr(key, 10)||':',':')-1) NOT IN (SELECT value FROM json_each(?))";
        self.db.execute(sql, [live])?;
        removed.views = self.db.execute(
            "DELETE FROM views WHERE (worktree_id,session_id,agent_id) NOT IN
            (SELECT value->>0,value->>1,value->>2 FROM json_each(?))",
            [consumers],
        )?;
        removed.counts = self.db.execute(
            "DELETE FROM counts WHERE counted_at < ? AND NOT EXISTS
            (SELECT 1 FROM files f WHERE f.blob=counts.blob AND f.language=counts.language
                AND f.counter_version=counts.counter_version) AND NOT EXISTS
            (SELECT 1 FROM states s WHERE s.measure='complexity' AND s.blob=counts.blob)",
            [options.cutoff],
        )?;
        loop {
            let n = self.db.execute(
                "DELETE FROM coverage WHERE (result_key,provider_version) IN
                (SELECT result_key,provider_version FROM coverage WHERE provider_version < ?1 OR
                CASE WHEN ?2 IS NULL THEN recorded_at < ?3 ELSE result_key NOT IN
                (SELECT value FROM json_each(?2)) END LIMIT 64)",
                params![COVERAGE_RECORD_VERSION, kept, options.cutoff],
            )?;
            removed.coverage += n;
            if n < 64 {
                break;
            }
        }
        removed.parts = self.sweep_parts(options.cutoff)?;
        removed.checks = self.db.execute(
            "DELETE FROM checks WHERE id NOT IN (SELECT check_id FROM states
            UNION SELECT check_id FROM views UNION SELECT check_id FROM transitions)",
            [],
        )?;
        self.db
            .execute_batch("DROP INDEX IF EXISTS states_by_blob; PRAGMA incremental_vacuum(256)")?;
        Ok(removed)
    }
    fn sweep_parts(&self, cutoff: i64) -> Result<usize> {
        let mut marked = HashSet::new();
        let mut query = self
            .db
            .prepare("SELECT record FROM coverage WHERE recorded_at < ?")?;
        for bytes in query.query_map([cutoff.saturating_add(parts::REFRESH)], |r| {
            r.get::<_, Vec<u8>>(0)
        })? {
            marked.extend(parts::ids(&bytes?));
        }
        let mut old = self
            .db
            .prepare("SELECT id FROM coverage_parts WHERE used_at < ?")?
            .query_map([cutoff], |r| r.get::<_, i64>(0))?
            .collect::<Result<Vec<_>>>()?;
        old.retain(|id| !marked.contains(id));
        let mut count = 0;
        for batch in old.chunks(256) {
            count += self.db.execute(
                "DELETE FROM coverage_parts WHERE used_at < ? AND id IN
                (SELECT value FROM json_each(?))",
                params![cutoff, to_string(&Value::from(batch))],
            )?;
        }
        Ok(count)
    }
}
