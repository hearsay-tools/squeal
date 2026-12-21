//! 032-394 (011 C4 as amended for 011-33 and 011-491; 0.1.812
//! `releaseRunning`, `handover`): work a retiring engine did not finish stays
//! `queued` for the next start of this worktree. Read in the start snapshot
//! and written before the retirement fence, on the root's Main FIFO. Other
//! worktrees' rows are never marked, nor a row whose key moved; a running
//! row is changed only for this engine's own claimed selection. A key a
//! revision withdrew stays NULL: no key, freshness or claim is restored.
use super::queue::Request;
use crate::{
    results,
    writer::{Job, Priority, Writer},
};
use rusqlite::{Transaction, params};
use squeal_engine::assembly::{Claimed, Handover};
use squeal_store::repos::TestFileRef;
use std::io;

/// This worktree's rows left `queued`, at any key or none. A NULL key
/// proves no identity, freshness or claim; the engine resolves each file.
pub(super) fn load(tx: &Transaction<'_>, root: &str) -> rusqlite::Result<Vec<TestFileRef>> {
    let mut stmt = tx.prepare(
        "SELECT project,path FROM test_file_keys
         WHERE worktree_id=? AND pending='queued' ORDER BY project,path",
    )?;
    stmt.query_map([root], |r| {
        Ok(TestFileRef::new(
            r.get_ref(0)?.as_str()?,
            r.get_ref(1)?.as_str()?,
        ))
    })?
    .collect()
}

/// This run's own result at this key is committed in this worktree, even if
/// its ack was lost: its verified witness names the run and the accepted
/// key. A peer's or sibling's result, an older run, a cancelled run without
/// states and an unknown observation (no key) are not acceptance. Neither
/// is a witness the history budget or verification cannot read: unproven,
/// the file stays owed, and one file never fails the whole handover.
fn accepted(tx: &Transaction<'_>, root: &str, c: &Claimed) -> rusqlite::Result<bool> {
    let known = match results::load_selected(tx, root, std::slice::from_ref(&c.file)) {
        Err(rusqlite::Error::InvalidQuery) => return Ok(false),
        known => known?,
    };
    Ok(known
        .into_iter()
        .flatten()
        .any(|k| k.run.run_id == c.run && k.key.as_deref() == Some(&c.key) && !k.states.is_empty()))
}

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
            WHERE worktree_id=?1 AND project=?2 AND path=?3";
        let keyed = format!("{scope} AND (key=?4 OR key IS NULL)");
        let mut claimed = tx.prepare(&format!(
            "{keyed} AND (pending IS NULL OR pending='running')"
        ))?;
        let mut queued = tx.prepare(&format!("{keyed} AND pending IS NULL"))?;
        let mut inherited = tx.prepare(&format!("{scope} AND pending IS NULL"))?;
        let mut marked = vec![];
        for c in &handover.claimed {
            if !accepted(tx, &root, c)?
                && claimed.execute(params![root, c.file.project, c.file.path, c.key])? == 1
            {
                marked.push(c.file.clone());
            }
        }
        for (file, key) in &handover.queued {
            if queued.execute(params![root, file.project, file.path, key])? == 1 {
                marked.push(file.clone());
            }
        }
        for file in &handover.inherited {
            if inherited.execute(params![root, file.project, file.path])? == 1 {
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
