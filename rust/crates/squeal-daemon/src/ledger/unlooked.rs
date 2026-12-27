//! 032-1051: a daemon starts from what the last one left, and files can have
//! changed since. One row per worktree says so. It holds the incarnation that
//! wrote it, which takes it away in the transaction of its first pass over the
//! disk. That one also withdraws what changed. If an input that git ignores
//! has changed, the first whole inventory takes the row away instead. A row
//! that stays behind says that this daemon ended before it had looked.
use rusqlite::{OptionalExtension, Result, Transaction};
use squeal_engine::assembly::Installs;
use squeal_json::{JsString, Object, Value, parse, to_string};
use squeal_store::repos::unlooked_meta_key;

const INSTALLS: &str = "installs";

/// Every start of a daemon, also of the stable release, changes it. So a row
/// with it is of the last one, and no other wrote keys since.
fn registered(tx: &Transaction<'_>, id: &str) -> Result<Option<i64>> {
    let at = "SELECT registered_at FROM worktrees WHERE id=?";
    tx.query_row(at, [id], |r| r.get(0)).optional()
}

/// With each inventory, in its transaction: the packages that its keys were made
/// with. None: a start cannot tell, and waits for its first whole inventory.
pub(crate) fn made_with(tx: &Transaction<'_>, id: &str, installs: Option<&Installs>) -> Result<()> {
    let name = super::key(id, INSTALLS);
    let (Some(installs), Some(at)) = (installs, registered(tx, id)?) else {
        tx.execute("DELETE FROM meta WHERE key=?", [name])?;
        return Ok(());
    };
    let mut roots = Object::new();
    for (root, fingerprint) in installs {
        roots.insert(root, fingerprint);
    }
    let value = format!("{at} {}", to_string(&Value::Object(roots)));
    if super::get(tx, &name)?.as_ref() != Some(&value) {
        super::put(tx, &name, &value)?;
    }
    Ok(())
}

/// Call before this start registers.
pub fn installs(tx: &Transaction<'_>, id: &str) -> Result<Option<Installs>> {
    let row = super::get(tx, &super::key(id, INSTALLS))?;
    let (Some(row), Some(at)) = (row, registered(tx, id)?) else {
        return Ok(None);
    };
    let Some(roots) = row
        .strip_prefix(&format!("{at} "))
        .and_then(|r| parse(r).ok())
    else {
        return Ok(None);
    };
    let entry =
        |(root, v): (&JsString, &Value)| Some((root.as_str()?.to_owned(), v.as_str()?.to_owned()));
    Ok(roots
        .as_object()
        .and_then(|roots| roots.iter().map(entry).collect()))
}

/// Call inside the registration job. A new worktree has no result that could be
/// outdated, and its first start need not wait. `copies`: results come later.
/// Answers whether there is a row to take away.
pub fn owe(tx: &Transaction<'_>, id: &str, incarnation: &str, copies: bool) -> Result<bool> {
    let key = unlooked_meta_key(id);
    let current =
        "SELECT EXISTS(SELECT 1 FROM known_states WHERE worktree_id=? AND validity='current')";
    if copies || tx.query_row(current, [id], |r| r.get(0))? {
        super::put(tx, &key, incarnation)?;
        return Ok(true);
    }
    tx.execute("DELETE FROM meta WHERE key=?", [key])?;
    Ok(false)
}

/// Not the row of a later daemon.
pub(crate) fn looked(tx: &Transaction<'_>, id: &str, incarnation: &str) -> Result<()> {
    tx.execute(
        "DELETE FROM meta WHERE key=? AND value=?",
        [&unlooked_meta_key(id), incarnation],
    )?;
    Ok(())
}
