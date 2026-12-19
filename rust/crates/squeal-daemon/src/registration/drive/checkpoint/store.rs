//! The lane and the open checkpoint become visible together. A fast lane
//! with every listed file is still excluded by lastCompletedFull.
use super::{Active, Owner, Request, epoch};
use crate::writer::{Job, Priority};
use squeal_json::{Value, to_string};
use std::io;

pub(super) fn uuid() -> io::Result<String> {
    let mut b = crate::primitives::random_bytes()?;
    b[6] = (b[6] & 15) | 64;
    b[8] = (b[8] & 63) | 128;
    let mut id = squeal_keys::digest::hex(&b);
    for i in [20, 16, 12, 8] {
        id.insert(i, '-');
    }
    Ok(id)
}

pub(super) fn open(owner: &Owner, active: &Active) -> io::Result<Request<()>> {
    let at = epoch()?;
    let worktree = owner.id.clone();
    let id = active.id.clone();
    let revision = active.revision;
    let fast = active.fast;
    let files = to_string(&Value::Array(
        active.queue.iter().map(|f| f.json()).collect(),
    ));
    Ok(Request::new(Job::new(
        worktree.clone(),
        Priority::Ledger,
        move |tx| {
            tx.execute(
                "INSERT INTO checkpoints(id,worktree_id,revision,kind,test_files,started_at)
                 VALUES (?,?,?,'run-all',?,?)",
                (&id, &worktree, revision, &files, at),
            )?;
            if fast {
                let written = tx.execute(
                    "INSERT INTO meta(key,value) VALUES (?,json_object(?,'fast'))
                     ON CONFLICT(key) DO UPDATE SET value=json_patch(meta.value,excluded.value)
                     WHERE json_type(meta.value)='object'",
                    (format!("checkpoint-lanes.{worktree}"), &id),
                )?;
                if written != 1 {
                    return Err(rusqlite::Error::InvalidQuery);
                }
            }
            Ok(())
        },
    )))
}

pub(super) fn finish(owner: &Owner, active: Active, end: &'static str) -> io::Result<Request<()>> {
    let at = epoch()?;
    let mut ids = active.joined;
    ids.push(active.id);
    let wt = owner.id.clone();
    Ok(Request::new(Job::new(
        wt.clone(),
        Priority::Ledger,
        move |tx| {
            let mut finish = tx.prepare(
                "UPDATE checkpoints SET completed_at=?,end_state=?
                 WHERE id=? AND worktree_id=? AND end_state IS NULL",
            )?;
            for id in &ids {
                finish.execute((at, end, id, &wt))?;
            }
            Ok(())
        },
    )))
}
