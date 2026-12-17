//! Durable visibility at the shared-input commit, not the next owner poll.
use crate::{
    inventory::{Delta, Growth},
    results,
};
use rusqlite::{Error, OptionalExtension, Result, Statement, Transaction};

const GET: &str = "SELECT value FROM meta WHERE key=?";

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

pub(super) fn withdrawn_since(tx: &Transaction<'_>, id: &str, applied: u64) -> Result<bool> {
    newer(
        &mut tx.prepare(GET)?,
        format!("dev.inventory.withdrawn.{id}"),
        applied,
    )
}

fn withdraw(
    invalidate: &mut results::Invalidation<'_>,
    put: &mut Statement<'_>,
    id: &str,
    project: &str,
    stamp: u64,
) -> Result<()> {
    if invalidate.project(id, project)? {
        remember(put, format!("dev.inventory.withdrawn.{id}"), stamp)?;
    }
    Ok(())
}

/// Only an inventory can put back a key. Check its applied stamp after
/// replacing membership (including newly listed projects), but before
/// advancing project stamps for any additions of its own.
pub(super) fn publish(
    tx: &Transaction<'_>,
    id: &str,
    delta: &Delta,
    inventory_at: Option<u64>,
) -> Result<Growth> {
    let (growth, projects) = delta.merge_projects(tx)?;
    if projects.is_empty() && inventory_at.is_none_or(|stamp| stamp == growth.before) {
        return Ok(growth);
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
                withdraw(&mut invalidate, &mut put, id, project, growth.before)?;
            }
        }
    }
    if !projects.is_empty() {
        for project in &projects {
            remember(
                &mut put,
                format!("dev.inventory.project.{project}"),
                growth.after,
            )?;
        }
        // Scan only the compact root/project directory, once per growing
        // transaction. Reach keys by the (worktree_id, project) prefix.
        let mut stmt = tx.prepare(
            "SELECT worktree_id,project FROM worktree_environment_hashes WHERE worktree_id<>?",
        )?;
        let mut rows = stmt.query([id])?;
        while let Some(row) = rows.next()? {
            let project = row.get_ref(1)?.as_str()?;
            if projects.contains(project) {
                withdraw(
                    &mut invalidate,
                    &mut put,
                    row.get_ref(0)?.as_str()?,
                    project,
                    growth.after,
                )?;
            }
        }
    }
    Ok(growth)
}
