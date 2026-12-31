//! 032-1051: a daemon starts from what the last one left, and files can have
//! changed since. One row per worktree says so. It holds the incarnation that
//! wrote it, which takes it away in the transaction of its first pass over the
//! disk. That one also withdraws what changed. If an input that git ignores
//! has changed, the first whole inventory takes the row away instead. A row
//! that stays behind says that this daemon ended before it had looked.
use rusqlite::{OptionalExtension, Result, Transaction};
use squeal_engine::assembly::{Folders, Installs};
use squeal_json::{JsString, Object, Value, object, parse, to_string};
use squeal_store::repos::unlooked_meta_key;

const INSTALLS: &str = "installs";
const FOLDERS: &str = "folders";

/// Every start of a daemon, also of the stable release, changes it. So a row
/// with it is of the last one, and no other wrote keys since.
fn registered(tx: &Transaction<'_>, id: &str) -> Result<Option<i64>> {
    let at = "SELECT registered_at FROM worktrees WHERE id=?";
    tx.query_row(at, [id], |r| r.get(0)).optional()
}

fn note(tx: &Transaction<'_>, id: &str, what: &str, value: Option<Value>) -> Result<()> {
    let name = super::key(id, what);
    let (Some(value), Some(at)) = (value, registered(tx, id)?) else {
        tx.execute("DELETE FROM meta WHERE key=?", [name])?;
        return Ok(());
    };
    let value = format!("{at} {}", to_string(&value));
    if super::get(tx, &name)?.as_ref() != Some(&value) {
        super::put(tx, &name, &value)?;
    }
    Ok(())
}

fn noted(tx: &Transaction<'_>, id: &str, what: &str) -> Result<Option<Value>> {
    let row = super::get(tx, &super::key(id, what))?;
    let (Some(row), Some(at)) = (row, registered(tx, id)?) else {
        return Ok(None);
    };
    let value = row.strip_prefix(&format!("{at} "));
    Ok(value.and_then(|v| parse(v).ok()))
}

/// With each inventory, in its transaction: the packages that its keys were made
/// with, and the folders whose names they have (032-1272). None: a start cannot
/// tell, and waits for its first whole inventory.
pub(crate) fn made_with(
    tx: &Transaction<'_>,
    id: &str,
    installs: Option<&Installs>,
    folders: Option<&Folders>,
) -> Result<()> {
    let installs = installs.map(|installs| {
        let mut roots = Object::new();
        for (root, fingerprint) in installs {
            roots.insert(root, fingerprint);
        }
        Value::Object(roots)
    });
    note(tx, id, INSTALLS, installs)?;
    let folders = folders.map(|f| object! {"names"=>f.names.as_str(), "paths"=>&f.paths});
    note(tx, id, FOLDERS, folders)
}

/// Call before this start registers.
pub fn installs(tx: &Transaction<'_>, id: &str) -> Result<Option<Installs>> {
    let entry =
        |(root, v): (&JsString, &Value)| Some((root.as_str()?.to_owned(), v.as_str()?.to_owned()));
    let roots = noted(tx, id, INSTALLS)?;
    let roots = roots.as_ref().and_then(Value::as_object);
    Ok(roots.and_then(|roots| roots.iter().map(entry).collect()))
}

/// Call before this start registers.
pub fn folders(tx: &Transaction<'_>, id: &str) -> Result<Option<Folders>> {
    let read = |v: &Value| {
        let paths = v["paths"].as_array()?.iter();
        Some(Folders {
            paths: paths
                .map(|p| p.as_str().map(str::to_owned))
                .collect::<Option<_>>()?,
            names: v["names"].as_str()?.to_owned(),
        })
    };
    Ok(noted(tx, id, FOLDERS)?.as_ref().and_then(read))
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
