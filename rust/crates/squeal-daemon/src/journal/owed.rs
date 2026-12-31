//! 032-394 (011 C4 as amended for 011-33 and 011-491; 0.1.812
//! `releaseRunning`, `handover`): work a retiring engine did not finish stays
//! `queued` for the next start of this worktree. Read in the start snapshot
//! and written before the retirement fence, on the root's Main FIFO. Other
//! worktrees' rows are never marked, nor a row whose key moved; a running
//! row is changed only for this engine's own claimed selection. A key a
//! revision withdrew stays NULL: no key, freshness or claim is restored.
use super::queue::Request;
use crate::{
    ledger, results,
    writer::{Effect, Job, Priority, Writer},
};
use rusqlite::{Transaction, params};
use squeal_engine::assembly::{Claimed, Handover};
use squeal_store::repos::{HEARTBEAT_GRACE_INTERVALS, TestFileRef};
use std::{
    io,
    time::{SystemTime, UNIX_EPOCH},
};

/// This worktree's rows left `queued`, at any key or none, and its dead
/// `running` claims (011 C4: "queued or running"; 032-397 S2, 453). A NULL
/// key proves no identity, freshness or claim; the engine resolves each file.
///
/// Only this root's clone claims its rows, and registration fenced its
/// writer before this snapshot: a `running` row here is a kill's leftover.
/// A legacy daemon of this worktree may still own its claims unless its
/// recorded heartbeat proves it gone: older than its positive interval's
/// grace by a readable clock (the STRICT columns hold only integers or
/// NULL). A fresh, missing or future heartbeat, a missing or non-positive
/// interval, or no clock keeps the claim: never a duplicate run. That check is defensive only (ADR 0006 decision 6 rejects
/// live TS and Rust writers on one store): this start's Revision withdrawal
/// (404) and inventory can still rewrite such a row. Other worktrees' rows
/// are never read.
pub(super) fn load(tx: &Transaction<'_>, root: &str) -> rusqlite::Result<Vec<TestFileRef>> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok());
    let mut stmt = tx.prepare(
        "SELECT project,path FROM test_file_keys WHERE worktree_id=?1
         AND (pending='queued' OR (pending='running' AND NOT EXISTS (
            SELECT 1 FROM worktrees w WHERE w.id=?1 AND w.daemon_socket IS NOT NULL
            AND NOT coalesce(w.daemon_heartbeat_interval_ms>0
                AND ?2-w.daemon_heartbeat_at>w.daemon_heartbeat_interval_ms*?3, 0))))
         ORDER BY project,path",
    )?;
    stmt.query_map(params![root, now, HEARTBEAT_GRACE_INTERVALS], |r| {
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
/// `scheduled`: it names all that waits, so no revision has to (032-885).
pub(super) fn hand_over(
    writer: &Writer,
    root: &str,
    handover: Handover,
    scheduled: bool,
) -> io::Result<Vec<TestFileRef>> {
    let root = root.to_owned();
    let nothing = !scheduled && handover == Handover::default();
    let job = Job::new(root.clone(), Priority::Ledger, move |tx| {
        results::settle(tx, &root)?;
        if nothing {
            return Ok(vec![]);
        }
        if scheduled {
            ledger::unanswered::settled(tx, &root)?;
        }
        // A withdrawn key (NULL until an inventory proves it) keeps the
        // queue intent without restoring the key or claiming freshness.
        let scope = "UPDATE main.test_file_keys SET pending='queued'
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
    });
    Request::new(job.declared(|| Effect::Worktree)).wait(writer)
}
