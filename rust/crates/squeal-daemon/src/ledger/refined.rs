//! Row 032-448: the native owner of `refined.<worktree>` (spec 001 D2 as amended;
//! stable's owner is `src/core/scheduler/refined.ts`). Every reader holds a revision
//! above it unlisted, so a marker a stable daemon left must advance with the native
//! inventory, or the next revision stays unlisted forever.
use super::{Cursor, get, put};
use rusqlite::{Result, Transaction};
use squeal_keys::js_number::string_to_number;

/// The runner part of `cursor`'s revision is applied. Call only in the inventory
/// transaction, after `replace_exact` checked `cursor` against the durable ledger, so
/// it names exactly the revision that inventory lists. The native inventory commits
/// in one transaction, so no slice holds it back (stable's `holdPending`).
///
/// Keeps a marker only when every reader reads it as a whole number at or above the
/// revision (`readRefined`: `Number.isInteger(Number(raw))`, as `header.rs` reads it),
/// so a stale completion never lowers it. Anything else, including `Infinity`, a
/// fraction or `NaN`, is replaced by the checked revision. Returns the marker from
/// before.
pub(crate) fn applied(tx: &Transaction<'_>, cursor: &Cursor) -> Result<Option<i64>> {
    write(tx, cursor, cursor.revision, |kept, revision| {
        kept >= revision
    })
}

/// Only some files of `cursor`'s revision are listed (032-560). Without a marker, or
/// with one from a listing before the stored walks were checked, a reader would take
/// them for all.
pub(crate) fn pending(tx: &Transaction<'_>, cursor: &Cursor) -> Result<Option<i64>> {
    write(tx, cursor, cursor.revision - 1, |kept, before| {
        kept <= before
    })
}

/// As `readRefined`: None for a marker that is no whole number.
pub(super) fn read(raw: Option<&str>) -> Option<f64> {
    raw.map(string_to_number)
        .filter(|n| n.is_finite() && n.fract() == 0.0)
}

fn write(
    tx: &Transaction<'_>,
    cursor: &Cursor,
    revision: i64,
    holds: impl Fn(f64, f64) -> bool,
) -> Result<Option<i64>> {
    let key = format!("refined.{}", cursor.id);
    let kept = read(get(tx, &key)?.as_deref());
    #[allow(clippy::cast_precision_loss)] // Revisions are SQLite integers far below 2^53.
    if !kept.is_some_and(|n| holds(n, revision as f64)) {
        put(tx, &key, &revision.to_string())?;
    }
    #[allow(clippy::cast_possible_truncation)] // A whole number, as above.
    Ok(kept.map(|n| n as i64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    /// What the marker is after a first part of revision 7.
    fn after(marker: Option<&str>) -> Option<String> {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT) STRICT")
            .unwrap();
        let tx = db.transaction().unwrap();
        if let Some(marker) = marker {
            put(&tx, "refined.w", marker).unwrap();
        }
        let cursor = Cursor {
            id: "w".into(),
            revision: 7,
            stamp: None,
        };
        pending(&tx, &cursor).unwrap();
        let left = get(&tx, "refined.w").unwrap();
        applied(&tx, &cursor).unwrap();
        assert_eq!(get(&tx, "refined.w").unwrap().unwrap(), "7");
        left
    }

    /// Readers hold a revision above the marker unlisted, and none without one.
    #[test]
    fn a_first_part_never_marks_its_revision_listed() {
        for marker in [None, Some("7"), Some("9"), Some("x"), Some("Infinity")] {
            assert_eq!(after(marker).unwrap(), "6", "{marker:?}");
        }
        for marker in ["6", "2"] {
            assert_eq!(after(Some(marker)).unwrap(), marker);
        }
    }
}
