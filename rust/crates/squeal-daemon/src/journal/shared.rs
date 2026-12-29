//! Durable visibility at the shared-input commit, not the next owner poll.
use crate::{
    inventory::{
        Delta, Grown, Growth,
        replay::{Additions, Step},
    },
    results,
    writer::Taken,
};
use rusqlite::{Error, OptionalExtension, Result, Statement, Transaction};
use squeal_store::repos::TestFileRef;

const GET: &str = "SELECT value FROM meta WHERE key=?";

/// Reach keys by the (worktree_id, project) prefix. The directory also keeps
/// thousands of roots with nothing to take (032-546): step through the first
/// column of both primary keys to the few others.
const PEERS: &str = "WITH RECURSIVE
    k(w) AS (SELECT min(worktree_id) FROM test_file_keys UNION ALL
        SELECT (SELECT min(worktree_id) FROM test_file_keys WHERE worktree_id>w)
        FROM k WHERE w IS NOT NULL),
    s(w) AS (SELECT min(worktree_id) FROM known_states UNION ALL
        SELECT (SELECT min(worktree_id) FROM known_states WHERE worktree_id>w)
        FROM s WHERE w IS NOT NULL)
    SELECT worktree_id,project FROM worktree_environment_hashes
    WHERE worktree_id<>? AND worktree_id IN (SELECT w FROM k UNION SELECT w FROM s)";

fn remember(put: &mut Statement<'_>, key: String, stamp: u64) -> Result<()> {
    put.execute([key, stamp.to_string()])?;
    Ok(())
}

fn newer(query: &mut Statement<'_>, key: String, applied: u64) -> Result<bool> {
    let last = query
        .query_row([&key], |r| r.get::<_, String>(0))
        .optional()?;
    match last {
        Some(raw) => {
            let stamp = raw.parse::<u64>().map_err(|_| {
                Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    format!("invalid journal stamp: {key}").into(),
                )
            })?;
            Ok(stamp > applied)
        }
        None => Ok(false),
    }
}

/// The files without a key, if a peer took any since `applied`.
pub(super) fn withdrawn_since(
    tx: &Transaction<'_>,
    id: &str,
    applied: u64,
) -> Result<Option<Vec<TestFileRef>>> {
    let key = format!("dev.inventory.withdrawn.{id}");
    if !newer(&mut tx.prepare(GET)?, key, applied)? {
        return Ok(None);
    }
    tx.prepare("SELECT project,path FROM test_file_keys WHERE worktree_id=? AND key IS NULL")?
        .query_map([id], |r| {
            Ok(TestFileRef {
                project: r.get(0)?,
                path: r.get(1)?,
            })
        })?
        .collect::<Result<_>>()
        .map(Some)
}

fn withdraw(
    invalidate: &mut results::Invalidation<'_>,
    put: &mut Statement<'_>,
    id: &str,
    project: &str,
    grown: &Grown<'_>,
    stamp: u64,
) -> Result<()> {
    let withdrawn = match grown {
        Grown::All => invalidate.project(id, project)?,
        Grown::Files(paths) => invalidate.files(id, project, paths)?,
    };
    if withdrawn {
        remember(put, format!("dev.inventory.withdrawn.{id}"), stamp)?;
    }
    Ok(())
}

/// Only an inventory can put back a key. Check its applied stamp after
/// replacing membership (including newly listed projects), but before
/// advancing project stamps for any additions of its own.
/// Also tells what it took from other worktrees.
pub(super) fn publish(
    tx: &Transaction<'_>,
    id: &str,
    delta: &Delta,
    inventory_at: Option<u64>,
) -> Result<(Growth, Vec<Taken>, Option<Step>)> {
    let mut added = Additions::default();
    let (growth, projects) = delta.merge_projects(tx, &mut added)?;
    let mut taken = Vec::new();
    if projects.is_empty() && inventory_at.is_none_or(|stamp| stamp == growth.before) {
        return Ok((growth, taken, None));
    }
    let mut put = tx.prepare("INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)")?;
    let mut invalidate = results::Invalidation::new(tx)?;
    if let Some(applied) = inventory_at
        && applied != growth.before
    {
        // A full replacement may have delisted every withdrawn key. Only
        // the claims we actually remove below can now need restoration.
        tx.execute(
            "DELETE FROM meta WHERE key=?",
            [format!("dev.inventory.withdrawn.{id}")],
        )?;
        let mut stmt =
            tx.prepare("SELECT project FROM worktree_environment_hashes WHERE worktree_id=?")?;
        let mut query = tx.prepare(GET)?;
        let mut rows = stmt.query([id])?;
        while let Some(row) = rows.next()? {
            let project = row.get_ref(0)?.as_str()?;
            if newer(
                &mut query,
                format!("dev.inventory.project.{project}"),
                applied,
            )? {
                // Its keys predate a growth whose files nobody kept: all of them.
                let all = Grown::All;
                withdraw(&mut invalidate, &mut put, id, project, &all, growth.before)?;
            }
        }
    }
    if !projects.is_empty() {
        for project in projects.keys() {
            remember(
                &mut put,
                format!("dev.inventory.project.{project}"),
                growth.after,
            )?;
        }
        let mut stmt = tx.prepare(PEERS)?;
        let mut rows = stmt.query([id])?;
        while let Some(row) = rows.next()? {
            let project = row.get_ref(1)?.as_str()?;
            if let Some(grown) = projects.get(project) {
                let peer = row.get_ref(0)?.as_str()?;
                withdraw(
                    &mut invalidate,
                    &mut put,
                    peer,
                    project,
                    grown,
                    growth.after,
                )?;
                let files = match grown {
                    Grown::All => None,
                    Grown::Files(paths) => Some(
                        paths
                            .iter()
                            .map(|p| TestFileRef::new(project, *p))
                            .collect(),
                    ),
                };
                taken.push((peer.into(), files));
            }
        }
    }
    invalidate.finish()?;
    Ok((growth, taken, added.step(growth)))
}

#[cfg(test)]
mod tests;
