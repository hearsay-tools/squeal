//! The first part after a broad withdrawal. No proof survives the revision
//! or another writer. Partition *this transaction's* rows, not a dirty list.
use super::*;

pub(crate) fn reclassify_partial(tx: &Transaction<'_>, wt: &str, proven: &Proven) -> Result<()> {
    // `classify` cannot match a NULL key, whatever the witness. Demand wins
    // even over an unknown outcome. Do not touch a state with no file row,
    // or fire its marker trigger when both derived columns already match.
    let validity = "CASE WHEN k.pending IS NOT NULL THEN 'pending'
        WHEN s.outcome='unknown' THEN 'unknown' ELSE 'stale' END";
    tx.execute(
        &format!(
            "UPDATE main.known_states AS s SET validity={validity},pending_phase=k.pending
             FROM test_file_keys k JOIN checks c ON c.project=k.project AND c.test_path=k.path
             WHERE k.worktree_id=?1 AND k.key IS NULL AND c.kind IN ('test','file')
             AND s.worktree_id=?1 AND s.check_id=c.id
             AND (s.validity IS NOT {validity} OR s.pending_phase IS NOT k.pending)"
        ),
        [wt],
    )?;
    // A surviving key need not be one we brought. Recheck every witness,
    // including the ones for files a different writer touched.
    reclassify_beside(tx, wt, &[], Files::Keyed, proven)
}
