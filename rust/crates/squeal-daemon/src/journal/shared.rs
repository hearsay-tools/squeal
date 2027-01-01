//! Durable visibility at the shared-input commit, not the next owner poll.
use crate::{
    inventory::{
        Delta, Grown, Growth, Shared, made_up,
        replay::{Additions, History, Step},
    },
    results,
    writer::{Effect, Job, Priority, Taken, Writer},
};
use rusqlite::{Error, OptionalExtension, Result, Statement, Transaction};
use squeal_store::repos::TestFileRef;
use std::io;

/// The necessary first row of dormant::lookup, not evidence for adoption.
/// Read alongside the import mark and the full observation snapshot. The
/// caller must still merge that snapshot and discard this hint on growth.
pub(super) fn candidate(
    tx: &Transaction<'_>,
    engine: &squeal_engine::assembly::WorktreeEngine,
) -> Result<bool> {
    let c = engine.control();
    if !c.ready || !c.no_edit || c.running || c.failed_runners != 0 {
        return Ok(true);
    }
    let mut at = tx.prepare("SELECT 1 FROM results WHERE key=? LIMIT 1")?;
    for file in engine.status_view().files() {
        if !file.current && (file.unconfirmed || at.exists([file.key])?) {
            return Ok(true);
        }
    }
    Ok(false)
}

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

pub(super) struct Publication<'a> {
    pub stamp: u64,
    pub history: Option<&'a History>,
    /// None when some project needed a full withdrawal.
    pub missed: Option<Vec<TestFileRef>>,
}

// Only the same uninterrupted steps that a reader could replay. A gap,
// forget, startup read or glob cannot prove a set of test files.
fn missed(
    reports: &[std::sync::Arc<crate::inventory::Shared>],
    project: &str,
) -> Option<Vec<TestFileRef>> {
    let mut files = std::collections::HashSet::new();
    for report in reports {
        if report.globs.iter().any(|g| g.project == project) {
            return None;
        }
        let Some(rows) = &report.observed else {
            continue;
        };
        for row in rows["environmentObserved"].as_array()? {
            if row["project"].as_str()? == project {
                return None;
            }
        }
        for row in rows["observed"].as_array()? {
            let file = TestFileRef::from_json(&row["testFile"])?;
            if file.project == project {
                files.insert(file);
            }
        }
    }
    (!files.is_empty()).then(|| files.into_iter().collect())
}

/// Those of `files` whose keys a step after `applied` took. All of a project of
/// which nobody can say that.
pub(super) fn newer_of<'a>(
    tx: &Transaction<'_>,
    files: impl Iterator<Item = &'a TestFileRef>,
    applied: u64,
    history: Option<&History>,
) -> Result<Vec<TestFileRef>> {
    let now = crate::inventory::stamp(tx)?;
    if now == applied {
        return Ok(vec![]);
    }
    let reports = history.and_then(|h| h.since(applied, now).ok());
    let mut query = tx.prepare(GET)?;
    // None: any of its files.
    let mut projects = std::collections::HashMap::new();
    let mut found = vec![];
    for file in files {
        if !projects.contains_key(&file.project) {
            let key = format!("dev.inventory.project.{}", file.project);
            let taken = match newer(&mut query, key, applied)? {
                true => reports.as_ref().and_then(|r| missed(r, &file.project)),
                false => Some(vec![]),
            };
            projects.insert(&file.project, taken);
        }
        let taken = &projects[&file.project];
        if taken.as_ref().is_none_or(|t| t.contains(file)) {
            found.push(file.clone());
        }
    }
    Ok(found)
}

/// Only an inventory, or a file's key that stands (`kept.rs`), can put back
/// a key. Check its applied stamp after
/// replacing membership (including newly listed projects), but before
/// advancing project stamps for any additions of its own.
/// Also tells what it took from other worktrees.
pub(super) fn publish(
    tx: &Transaction<'_>,
    id: &str,
    delta: &Delta,
    inventory_at: Option<&mut Publication<'_>>,
) -> Result<(Growth, Vec<Taken>, Option<Step>)> {
    let mut added = Additions::default();
    let (growth, projects) = delta.merge_projects(tx, &mut added)?;
    let mut taken = Vec::new();
    if projects.is_empty()
        && inventory_at
            .as_ref()
            .is_none_or(|p| p.stamp == growth.before)
    {
        return Ok((growth, taken, added.step(growth)));
    }
    let mut put = tx.prepare("INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)")?;
    let mut invalidate = results::Invalidation::new(tx)?;
    if let Some(publication) = inventory_at
        && publication.stamp != growth.before
    {
        let applied = publication.stamp;
        let reports = publication
            .history
            .and_then(|h| h.since(applied, growth.before).ok());
        if reports.is_none() {
            publication.missed = None;
        }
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
                let files = reports.as_ref().and_then(|r| missed(r, project));
                let grown = match &files {
                    Some(files) => Grown::Files(files.iter().map(|f| f.path.as_str()).collect()),
                    None => Grown::All,
                };
                withdraw(
                    &mut invalidate,
                    &mut put,
                    id,
                    project,
                    &grown,
                    growth.before,
                )?;
                match (&mut publication.missed, files) {
                    (Some(dirty), Some(files)) => dirty.extend(files),
                    _ => publication.missed = None,
                }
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

/// Before the engine of `id` starts: did the store let go of old random names?
/// Also `id` loses its keys of these files (032-1220).
pub(super) fn forget_made_up(
    writer: &Writer,
    id: &str,
    once: &str,
    shared: &Shared,
) -> io::Result<bool> {
    let Some(delta) = made_up::forgets(shared.observed.as_ref(), once)? else {
        return Ok(false);
    };
    let job = Job::journal(id, Priority::Ledger, move |tx, _| {
        let (_, taken, step) = publish(tx, "", &delta, None)?;
        Ok(((), Effect::Worktree.and_taken(taken, step)))
    });
    super::Request::new(job).wait(writer)?;
    Ok(true)
}

#[cfg(test)]
mod tests;
