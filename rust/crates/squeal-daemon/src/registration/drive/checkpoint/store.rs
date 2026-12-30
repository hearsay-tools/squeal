//! The lane and the open checkpoint become visible together. A fast lane
//! with every listed file is still excluded by lastCompletedFull.
use super::{Active, Owner, Request, epoch};
use crate::writer::{Job, Priority};
use rusqlite::Transaction;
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
    let reads = active.warmup.as_ref().map(|r| r.record(active));
    let files = to_string(&Value::Array(
        active.queue.iter().map(|f| f.json()).collect(),
    ));
    Ok(Request::new(
        Job::new(worktree.clone(), Priority::Ledger, move |tx| {
            tx.execute(
                "INSERT INTO checkpoints(id,worktree_id,revision,kind,test_files,started_at)
                 VALUES (?,?,?,'run-all',?,?)",
                (&id, &worktree, revision, &files, at),
            )?;
            if let Some(raw) = &reads {
                super::warmup::store(tx, &worktree, raw)?;
            }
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
        })
        .no_observations(),
    ))
}

/// `false` leaves the rows open: a later revision than the confirmed one was
/// recorded before this transaction, so nothing here proves a completion.
/// Only a completed row names the confirmed revision; others keep the requested.
pub(super) fn finish(
    worktree: &str,
    active: &Active,
    end: &'static str,
) -> io::Result<Request<bool>> {
    let at = epoch()?;
    let mut ids = active.joined.clone();
    ids.push(active.id.clone());
    let confirmed = (end == "completed").then_some(active.revision);
    let wt = worktree.to_owned();
    let reads = active.warmup.as_ref().map(|r| r.record(active));
    Ok(Request::new(
        Job::new(wt.clone(), Priority::Ledger, move |tx| {
            if let Some(revision) = confirmed {
                let latest: i64 = tx.query_row(
                    "SELECT coalesce(max(number),0) FROM revisions WHERE worktree_id=?",
                    [&wt],
                    |r| r.get(0),
                )?;
                if latest != revision {
                    return Ok(false);
                }
            }
            if let Some(raw) = &reads {
                super::warmup::store(tx, &wt, raw)?;
            }
            close(tx, &wt, &ids, at, end, confirmed)?;
            Ok(true)
        })
        .no_observations(),
    ))
}

pub(super) fn close(
    tx: &Transaction<'_>,
    worktree: &str,
    ids: &[String],
    at: i64,
    end: &str,
    confirmed: Option<i64>,
) -> rusqlite::Result<()> {
    let mut finish = tx.prepare(
        "UPDATE checkpoints SET completed_at=?,end_state=?,revision=coalesce(?,revision)
         WHERE id=? AND worktree_id=? AND end_state IS NULL",
    )?;
    for id in ids {
        finish.execute((at, end, confirmed, id, worktree))?;
    }
    Ok(())
}
