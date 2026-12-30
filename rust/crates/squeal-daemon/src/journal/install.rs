//! The same two header fields as stable, atomically with the key withdrawal.
use crate::{registration::notes, results::unresolved};
use rusqlite::{Result, Transaction};
use squeal_engine::assembly::MissingInstall;
use squeal_store::repos::TestFileRef;

pub(super) fn waiting(tx: &Transaction<'_>, id: &str) -> Result<bool> {
    tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM meta WHERE key=? AND value<>'false')",
        [format!("awaiting-install.{id}")],
        |r| r.get(0),
    )
}

pub(super) fn record(
    tx: &Transaction<'_>,
    id: &str,
    wait: Option<&MissingInstall>,
    revision: i64,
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
    // A previous listing is still visible, but none of its files has a key.
    let mut q = tx.prepare("SELECT project,path FROM test_file_keys WHERE worktree_id=?")?;
    let file = |r: &rusqlite::Row<'_>| {
        Ok(TestFileRef {
            project: r.get(0)?,
            path: r.get(1)?,
        })
    };
    let files = q.query_map([id], file)?.collect::<Result<Vec<_>>>()?;
    let reason = "no dependencies are installed in this worktree";
    let rows = files.iter().map(|f| (f, false, Some(reason)));
    unresolved::listed(tx, id, (revision, at), Some("install"), rows)?;
    let paths = &wait.workspaces;
    let value = if paths.is_empty() {
        "true".into()
    } else {
        squeal_json::to_string(&paths.clone().into())
    };
    tx.execute(
        "INSERT INTO meta VALUES(?,?),(?,?)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value WHERE value<>excluded.value",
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
