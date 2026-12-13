//! Durable visibility at the shared-input commit, not the next owner poll.
use crate::{
    inventory::{Delta, Growth},
    results,
};
use rusqlite::{Error, OptionalExtension, Result, Transaction};

fn remember(tx: &Transaction<'_>, key: String, stamp: u64) -> Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
        [key, stamp.to_string()],
    )?;
    Ok(())
}

fn newer(tx: &Transaction<'_>, key: String, applied: u64) -> Result<bool> {
    let last = tx
        .query_row("SELECT value FROM meta WHERE key=?", [&key], |r| {
            r.get::<_, String>(0)
        })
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
    newer(tx, format!("dev.inventory.withdrawn.{id}"), applied)
}

fn withdraw(tx: &Transaction<'_>, id: &str, project: &str, stamp: u64) -> Result<()> {
    if results::invalidate(tx, id, Some(project))? {
        remember(tx, format!("dev.inventory.withdrawn.{id}"), stamp)?;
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
        let mut rows = stmt.query([id])?;
        while let Some(row) = rows.next()? {
            let project = row.get_ref(0)?.as_str()?;
            if newer(tx, format!("dev.inventory.project.{project}"), applied)? {
                withdraw(tx, id, project, growth.before)?;
            }
        }
    }
    if !projects.is_empty() {
        for project in &projects {
            remember(tx, format!("dev.inventory.project.{project}"), growth.after)?;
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
                withdraw(tx, row.get_ref(0)?.as_str()?, project, growth.after)?;
            }
        }
    }
    Ok(growth)
}
