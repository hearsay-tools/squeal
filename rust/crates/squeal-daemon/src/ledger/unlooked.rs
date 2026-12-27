//! 032-1051: a daemon starts from what the last one left, and files can have
//! changed since. One row per worktree says so. It holds the incarnation that
//! wrote it, which takes it away in the transaction of its first pass over the
//! disk. That one also withdraws what changed. If an input that git ignores
//! has changed, the first whole inventory takes the row away instead. A row
//! that stays behind says that this daemon ended before it had looked.
use rusqlite::{Result, Transaction};
use squeal_store::repos::unlooked_meta_key;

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
