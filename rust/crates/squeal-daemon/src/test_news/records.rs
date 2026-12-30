//! The durable half of each check. Consumer-only identities are merged anew;
//! no mark, inferred validity, registration or attribution survives this cut.
use super::{
    budget::{CHECKS, Feed},
    rows::{check, js, outcome},
    *,
};
use crate::sql_budget::SqlBudget;
use rusqlite::{Row, params};
use squeal_hooks::news::{Observation, Validity};
use squeal_states::model;
use std::sync::Arc;

pub(super) struct Record {
    pub id: i64,
    pub check: model::CheckId,
    pub state: Option<Fact>,
}

pub(super) struct Fact {
    pub seen: Observation,
    pub validity: Validity,
    pub observed_at: Option<i64>,
    pub summary: Option<JsString>,
    pub born: i64,
    pub pending: bool,
    pub location: Option<news::SourceLocation>,
    pub origin: Option<String>,
    pub source: Option<String>,
    pub commit: Option<JsString>,
}

impl Record {
    pub fn decode(r: &Row<'_>) -> Result<Self> {
        let state = if let Some(seen) = r.get_ref(5)?.as_str_or_null()? {
            Some(Fact {
                seen: Observation {
                    outcome: outcome(seen)?,
                    fingerprint: js(r, 9)?,
                },
                validity: Validity::decode(
                    &squeal_json::Value::from(r.get_ref(6)?.as_str()?),
                    "validity",
                )
                .map_err(|_| Error::InvalidQuery)?,
                observed_at: r.get(7)?,
                summary: js(r, 8)?,
                born: r.get(10)?,
                pending: r.get_ref(17)?.as_str_or_null()?.is_some(),
                location: match js(r, 11)? {
                    Some(path) => Some(news::SourceLocation {
                        path,
                        line: r.get(12)?,
                        column: r.get(13)?,
                    }),
                    None => None,
                },
                origin: r.get(14)?,
                source: r.get(15)?,
                commit: js(r, 16)?,
            })
        } else {
            None
        };
        Ok(Self {
            id: r.get(0)?,
            check: check(r)?,
            state,
        })
    }
    fn order(&self) -> (&str, &str, &str, Option<&str>) {
        let c = &self.check;
        (
            &c.project,
            &c.test_path,
            c.kind.as_str(),
            c.full_name.as_deref(),
        )
    }
}

pub(super) struct Saved(pub Feed, pub Record);
pub(super) type Records = Vec<Arc<Saved>>;

pub(super) const SELECT: &str =
    "SELECT i.id,c.project,c.test_path,c.kind,c.full_name,s.outcome,s.validity,s.observed_at,
           s.summary,s.fingerprint,b.id,s.location_path,s.location_line,s.location_column,
           s.origin_kind,s.origin_worktree,s.origin_commit,s.pending_phase,s.commit_sha
    FROM ids i LEFT JOIN checks c ON c.id=i.id
    LEFT JOIN known_states s ON s.worktree_id=?1 AND s.check_id=i.id
    LEFT JOIN state_born b ON b.worktree_id=?1 AND b.check_id=i.id
    ORDER BY c.project,c.test_path,c.kind,c.full_name";

/// What the consumer was told of checks that its worktree no longer has.
const RETIRED: &str = "SELECT v.check_id FROM consumer_views v
    WHERE v.worktree_id=?1 AND session_id=?2 AND agent_id=?3
    AND NOT EXISTS (SELECT 1 FROM known_states s WHERE s.worktree_id=?1 AND s.check_id=v.check_id)";

/// The checks that a whole `load` reads.
pub(super) fn count(tx: &Transaction<'_>, key: &crate::consumers::Key) -> Result<usize> {
    let c = key.identity();
    let sql = format!(
        "SELECT (SELECT count(*) FROM known_states WHERE worktree_id=?1)
            + (SELECT count(*) FROM ({RETIRED}))"
    );
    let key = params![c.worktree_id, c.session_id, c.agent_id];
    Ok(tx.query_row(&sql, key, |r| r.get::<_, i64>(0))? as usize)
}

pub(super) fn load(
    tx: &Transaction<'_>,
    key: &crate::consumers::Key,
    seed: Option<&cache::Seed>,
) -> Result<Records> {
    let c = key.identity();
    let wt = &c.worktree_id;
    let mut limit = SqlBudget::guard(2 * CHECKS);
    let mut result = Vec::new();
    let mut append = |rows: &mut rusqlite::Rows<'_>| -> Result<()> {
        while let Some(row) = rows.next()? {
            let feed = Feed::capture(&mut limit, row)?;
            result.push(Arc::new(Saved(feed, Record::decode(row)?)));
        }
        Ok(())
    };
    if let Some(seed) = seed {
        let mut q=tx.prepare(&format!("WITH ids(id) AS (SELECT c.id FROM checks c CROSS JOIN known_states s ON s.check_id=c.id AND s.worktree_id=?1 WHERE c.project=?2 AND c.test_path=?3) {SELECT}"))?;
        for file in &seed.dirty {
            append(&mut q.query([wt, &file.project, &file.path])?)?;
        }
    } else {
        let mut q = tx.prepare(&format!(
            "WITH ids(id) AS (SELECT check_id FROM known_states WHERE worktree_id=?1) {SELECT}"
        ))?;
        append(&mut q.query([wt])?)?;
    }
    let mut retired = tx.prepare(&format!("WITH ids(id) AS ({RETIRED}) {SELECT}"))?;
    append(&mut retired.query(params![wt, c.session_id, c.agent_id])?)?;
    if let Some(seed) = seed {
        // In file order: ask once for each file.
        let mut last: Option<(&model::CheckId, bool)> = None;
        result.extend(
            (seed.base.records.iter())
                .filter(|saved| {
                    let c = &saved.1.check;
                    let dirty = match last {
                        Some((l, d))
                            if (&l.test_path, &l.project) == (&c.test_path, &c.project) =>
                        {
                            d
                        }
                        _ => seed.dirty.contains(&c.test_file()),
                    };
                    last = Some((c, dirty));
                    saved.1.state.is_some() && !dirty
                })
                .cloned(),
        );
    }
    result.sort_by(|x, y| x.1.order().cmp(&y.1.order()));
    Ok(result)
}
