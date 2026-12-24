//! The files that can have news for one consumer (032-577). Every check of any
//! other file is told as it is recorded: a passing one by the mark, a skipped
//! or unknown one by its row. The planner says and writes nothing about those,
//! so a read without them decides the same.
use super::*;
use rusqlite::params;

/// `?5`: a told failure that has not changed is no news either. A message
/// needs its file all the same, to say what still fails there. The planner
/// sees only the steps after `told_at`, from the newest back.
const FILES_SQL: &str = "WITH news(id) AS (
    SELECT s.check_id FROM known_states s INDEXED BY known_states_non_pass
    LEFT JOIN consumer_views v ON v.worktree_id=?1 AND v.session_id=?2 AND v.agent_id=?3 AND v.check_id=s.check_id
    WHERE s.worktree_id=?1 AND s.outcome!='pass' AND NOT (v.outcome IS s.outcome AND (s.outcome!='fail'
        OR ?5 AND v.fingerprint IS s.fingerprint AND coalesce((SELECT t.at FROM transitions t
            WHERE t.worktree_id=?1 AND t.check_id=s.check_id ORDER BY t.id DESC LIMIT 1),0)<=v.told_at))
    UNION SELECT v.check_id FROM consumer_views v
    LEFT JOIN known_states s ON s.worktree_id=?1 AND s.check_id=v.check_id
    WHERE v.worktree_id=?1 AND v.session_id=?2 AND v.agent_id=?3 AND s.outcome IS NOT v.outcome
    UNION SELECT check_id FROM state_born WHERE worktree_id=?1 AND id>?4)
SELECT DISTINCT c.project,c.test_path FROM news LEFT JOIN checks c USING(id)";

/// None where the store cannot say: without the marks every check is one.
pub(super) fn files(
    tx: &Transaction<'_>,
    pin: &Pin,
    changed_only: bool,
) -> Result<Option<HashSet<TestFileRef>>> {
    let Some(mark) = pin.told_up_to(tx)? else {
        return Ok(None);
    };
    let c = pin.key().identity();
    let mut q = tx.prepare(FILES_SQL)?;
    let rows = q.query_map(
        params![c.worktree_id, c.session_id, c.agent_id, mark, changed_only],
        |r| {
            Ok(TestFileRef::new(
                r.get_ref(0)?.as_str()?,
                r.get_ref(1)?.as_str()?,
            ))
        },
    )?;
    rows.collect::<Result<_>>().map(Some)
}

/// Whether the whole read would plan no entry and no mark. False on any doubt.
pub(crate) fn nothing(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    roots: &news::TempRoots,
) -> Result<bool> {
    let Some(files) = files(tx, pin, true)? else {
        return Ok(false);
    };
    if files.is_empty() {
        return Ok(true);
    }
    // An unproved result, a withheld one or a fingerprint of older rules: the
    // planner decides.
    let read = cache::limited(tx, pin, at, files, None, false)?;
    let plan = news::plan(&read.snapshot(roots), None);
    Ok(plan.entries.is_empty() && plan.patch == news::Patch::default())
}
