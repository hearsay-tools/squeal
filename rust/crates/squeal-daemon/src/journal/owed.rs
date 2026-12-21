//! 032-394 (011 C4 as amended for 011-33; 0.1.812 `releaseRunning` and
//! `handover`): keyed work a retiring engine did not finish stays `queued`
//! at its own key, for the next start of this worktree. Read in the start
//! snapshot and written before the retirement fence, on the root's Main FIFO.
//! Other worktrees' rows, another key and rows with a committed result at
//! the key are never marked; a running row is changed only for this
//! engine's own claimed selection. A key a revision withdrew stays NULL.
use super::queue::Request;
use crate::{
    results,
    writer::{Job, Priority, Writer},
};
use rusqlite::{Transaction, params};
use squeal_engine::assembly::Handover;
use squeal_store::repos::TestFileRef;
use std::io;

/// This worktree's rows left `queued`, each at its stored key: None where a
/// revision withdrew it. A NULL key proves no identity, freshness or claim.
pub(super) fn load(
    tx: &Transaction<'_>,
    root: &str,
) -> rusqlite::Result<Vec<(TestFileRef, Option<String>)>> {
    let mut stmt = tx.prepare(
        "SELECT project,path,key FROM test_file_keys
         WHERE worktree_id=? AND pending='queued' ORDER BY project,path",
    )?;
    stmt.query_map([root], |r| {
        Ok((
            TestFileRef::new(r.get_ref(0)?.as_str()?, r.get_ref(1)?.as_str()?),
            r.get(2)?,
        ))
    })?
    .collect()
}

// A result committed at the key settles the file, even when its ack was lost.
const UNSETTLED: &str = "AND NOT EXISTS (SELECT 1 FROM results r JOIN checks c ON c.id=r.check_id
    WHERE r.key=?4 AND c.project=?2 AND c.test_path=?3 AND c.kind IN ('test','file'))";

/// Mark the handover before the retirement fence. Returns the files marked.
pub(super) fn hand_over(
    writer: &Writer,
    root: &str,
    handover: Handover,
) -> io::Result<Vec<TestFileRef>> {
    if handover == Handover::default() {
        return Ok(vec![]);
    }
    let root = root.to_owned();
    Request::new(Job::new(root.clone(), Priority::Ledger, move |tx| {
        // A withdrawn key (NULL until an inventory proves it) keeps the
        // queue intent without restoring the key or claiming freshness.
        let scope = "UPDATE test_file_keys SET pending='queued'
            WHERE worktree_id=?1 AND project=?2 AND path=?3 AND (key=?4 OR key IS NULL)";
        let mut claimed = tx.prepare(&format!(
            "{scope} AND (pending IS NULL OR pending='running') {UNSETTLED}"
        ))?;
        let mut queued = tx.prepare(&format!("{scope} AND pending IS NULL {UNSETTLED}"))?;
        let mut marked = vec![];
        for (stmt, rows) in [
            (&mut claimed, &handover.claimed),
            (&mut queued, &handover.queued),
        ] {
            for (file, key) in rows {
                if stmt.execute(params![root, file.project, file.path, key])? == 1 {
                    marked.push(file.clone());
                }
            }
        }
        let mut unkeyed = tx.prepare(
            "UPDATE test_file_keys SET pending='queued'
             WHERE worktree_id=? AND project=? AND path=? AND key IS NULL AND pending IS NULL",
        )?;
        for file in &handover.unkeyed {
            if unkeyed.execute(params![root, file.project, file.path])? == 1 {
                marked.push(file.clone());
            }
        }
        if !marked.is_empty() {
            results::reclassify_files(tx, &root, &[], &marked)?;
        }
        Ok(marked)
    }))
    .wait(writer)
}
