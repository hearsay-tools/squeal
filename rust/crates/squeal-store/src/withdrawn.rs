//! 032-1256. A new file makes every key of a worktree unproven until the next
//! listing. One row of `meta` says so. The rows keep what they held, and each
//! connection hides them: the names `known_states` and `test_file_keys` are views.
//! A bare name is safe for a reader and refuses a write. `main.` names the rows as
//! they are, only where `squeal-store/tests/withdrawn.rs` allows it.
use crate::read::quote_identifier;
use rusqlite::{Connection, Result, Transaction};

/// The value says nothing. Only the worktree's own whole listing ends the row, or
/// a write of the withdrawal into the rows themselves.
pub const KEY: &str = "dev.withdrawn.";

/// `PRAGMA temp.schema_version` of a connection with these views and nothing else.
pub const VIEWS: i64 = 2;

/// The first half is asked once for a statement, the second one for each row.
const HIDDEN: &str = "EXISTS (SELECT 1 FROM main.meta
        WHERE key>'dev.withdrawn.' AND key<'dev.withdrawn/')
    AND worktree_id IN (SELECT substr(key,15) FROM main.meta
        WHERE key>'dev.withdrawn.' AND key<'dev.withdrawn/')";
/// A setup belongs to the worktree and has no key to lose.
const OF_A_FILE: &str = "EXISTS (SELECT 1 FROM main.checks c
    WHERE c.id=check_id AND c.kind IN ('test','file'))";

/// For a connection that reads one snapshot and is closed, once the snapshot is
/// taken. Without a hidden row the bare names are the tables, at no cost.
pub fn hide_in_snapshot(db: &Connection, unsynced: bool) -> Result<()> {
    let any = "SELECT EXISTS (SELECT 1 FROM main.meta
        WHERE key>'dev.withdrawn.' AND key<'dev.withdrawn/')";
    if unsynced || db.table_exists(Some("main"), "meta")? && db.query_row(any, [], |r| r.get(0))? {
        hide(db, unsynced)?;
    }
    Ok(())
}

/// For any other connection, before its first read of a main store. `unsynced`: see
/// `crate::unsynced`. It writes nothing to the store.
pub fn hide(db: &Connection, unsynced: bool) -> Result<()> {
    let lost = format!(
        "{HIDDEN} AND (validity IN ('current','pending') OR pending_phase IS NOT NULL)
         AND {OF_A_FILE}"
    );
    let mut validity = format!(
        "CASE WHEN {lost} THEN CASE outcome WHEN 'unknown' THEN 'unknown' ELSE 'stale' END
         ELSE validity END"
    );
    if unsynced {
        validity = format!("replace({validity},'current','unknown')");
    }
    let phase = format!("CASE WHEN {lost} THEN NULL ELSE pending_phase END");
    let states = [("validity", &*validity), ("pending_phase", &phase)];
    view(db, "known_states", &states)?;
    let key = format!("CASE WHEN {HIDDEN} THEN NULL ELSE key END");
    // What waits still waits, as nobody's claim.
    let pending = format!(
        "CASE WHEN {HIDDEN} AND pending IS NOT NULL
         THEN CASE WHEN pending IN ('queued','running') THEN 'queued' END ELSE pending END"
    );
    view(
        db,
        "test_file_keys",
        &[("key", &key), ("pending", &pending)],
    )
}

fn view(db: &Connection, table: &str, hidden: &[(&str, &str)]) -> Result<()> {
    let mut names = db.prepare("SELECT name FROM pragma_table_info(?,'main')")?;
    let mut columns = vec![];
    for name in names.query_map([table], |r| r.get::<_, String>(0))? {
        let name = name?;
        let quoted = quote_identifier(&name);
        let value = hidden.iter().find(|(c, _)| *c == name);
        columns.push(match value {
            Some((_, value)) => format!("{value} AS {quoted}"),
            None => quoted,
        });
    }
    // A store without the table has nothing to hide.
    if columns.is_empty() {
        return Ok(());
    }
    let columns = columns.join(",");
    db.execute_batch(&format!(
        "CREATE TEMP VIEW {table} AS SELECT {columns} FROM main.{table}"
    ))
}

/// From here on nothing of this worktree is proven. Any key or state that was, is
/// as if it had been taken. Whether that is new.
pub fn withdraw(tx: &Transaction<'_>, worktree: &str) -> Result<bool> {
    let row = "INSERT OR IGNORE INTO meta(key,value) VALUES (?,'1')";
    moved(tx, worktree, row)
}

/// The rows count again, if they did not. The caller makes them true in this same
/// transaction.
pub fn end(tx: &Transaction<'_>, worktree: &str) -> Result<bool> {
    moved(tx, worktree, "DELETE FROM meta WHERE key=?")
}

/// Readers that keep what they read compare this marker, which the triggers of the
/// two tables move.
fn moved(tx: &Transaction<'_>, worktree: &str, sql: &str) -> Result<bool> {
    if tx.execute(sql, [format!("{KEY}{worktree}")])? == 0 {
        return Ok(false);
    }
    tx.execute(
        "INSERT INTO meta(key,value) VALUES ('states-marker.'||?,lower(hex(randomblob(8))))
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [worktree],
    )?;
    Ok(true)
}
