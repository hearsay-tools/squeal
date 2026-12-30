//! The same two header fields as stable, atomically with the key withdrawal.
use crate::registration::notes;
use rusqlite::{Result, Transaction};
use squeal_engine::assembly::MissingInstall;

pub(super) fn record(
    tx: &Transaction<'_>,
    id: &str,
    wait: Option<&MissingInstall>,
    at: i64,
) -> Result<()> {
    let key = format!("awaiting-install.{id}");
    let Some(wait) = wait else {
        tx.execute(
            "UPDATE meta SET value='false' WHERE key=? AND value<>'false'",
            [key],
        )?;
        return Ok(());
    };
    let paths = &wait.workspaces;
    let value = if paths.is_empty() {
        "true".into()
    } else {
        squeal_json::to_string(&paths.clone().into())
    };
    tx.execute(
        "INSERT OR REPLACE INTO meta VALUES(?,?),(?,?)",
        (key, value, format!("install-command.{id}"), &wait.command),
    )?;
    let place = if paths.is_empty() {
        "in this worktree".into()
    } else {
        let more = if paths.len() > 3 {
            format!(" and {} more", paths.len() - 3)
        } else {
            String::new()
        };
        format!(
            "at this worktree's root or in {}{more}",
            paths[..paths.len().min(3)].join(", ")
        )
    };
    let text = format!(
        "no dependencies are installed {place}, so Squeal runs none of its tests and inherits none of their results. Run `{}` to install them: Squeal then inherits the results other worktrees recorded for the same code and dependencies, and runs the rest",
        wait.command
    );
    if notes::latest(tx, id, "install")?.as_ref() != Some(&text) {
        notes::insert(
            tx,
            id,
            notes::plain(at, text.into(), Some("install".into())),
            None,
        )?;
    }
    Ok(())
}
