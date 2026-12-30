//! Row 032-448: the native owner of `refined.<worktree>` (spec 001 D2 as amended;
//! stable's owner is `src/core/scheduler/refined.ts`). Every reader holds a revision
//! above it unlisted, so a marker a stable daemon left must advance with the native
//! inventory, or the next revision stays unlisted forever.
use super::{Cursor, get, key, put};
use rusqlite::{Result, Transaction};
use squeal_json::{Value, object, parse, to_string};
use squeal_keys::js_number::string_to_number;
use std::collections::BTreeSet;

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

const ASKED: &str = "asked";

/// 032-1211: `revision` leaves keys of these projects from before it. Their
/// inputs on the disk cannot show whether they still hold: a machine can have
/// changed, or a new file can be what an import finds now (032-1214). Only the
/// next listing can. None without such a project.
pub(crate) fn asks(revision: i64, projects: &[&str]) -> Option<String> {
    let names = projects.iter().map(|&p| Value::from(p)).collect();
    let row = object! {"revision"=>revision,"projects"=>Value::Array(names)};
    (!projects.is_empty()).then(|| to_string(&row))
}

/// One row, which the listing need not take away: it counts until `refined` is
/// at its revision, also for a later daemon. What an earlier revision asked for
/// and did not get yet is asked again.
pub(crate) fn asked(tx: &Transaction<'_>, id: &str, asks: &str) -> Result<()> {
    let names = |row: &Value| {
        let names = row["projects"].as_array().into_iter().flatten();
        names
            .filter_map(|p| p.as_str().map(str::to_owned))
            .collect::<BTreeSet<_>>()
    };
    let Some((before, row)) = waiting(tx, id)?.zip(parse(asks).ok()) else {
        return put(tx, &key(id, ASKED), asks);
    };
    let all: Vec<_> = names(&before).union(&names(&row)).cloned().collect();
    let all: Vec<_> = all.iter().map(String::as_str).collect();
    let revision = row["revision"].as_i64().unwrap_or(i64::MAX);
    put(tx, &key(id, ASKED), &self::asks(revision, &all).unwrap())
}

/// What `asked` left, while no whole listing has answered it.
fn waiting(tx: &Transaction<'_>, id: &str) -> Result<Option<Value>> {
    let asks = get(tx, &key(id, ASKED))?.and_then(|row| parse(&row).ok());
    let refined = read(get(tx, &format!("refined.{id}"))?.as_deref());
    #[allow(clippy::cast_precision_loss)] // As in `write`.
    Ok(asks.filter(|row| {
        let revision = row["revision"].as_i64();
        revision.is_some_and(|n| refined.is_none_or(|refined| refined < n as f64))
    }))
}

/// Whether a project's key of some revision still waits for that listing. One
/// that a first part of it wrote does not.
pub(crate) fn unconfirmed(
    tx: &Transaction<'_>,
    id: &str,
) -> Result<impl Fn(&str, i64) -> bool + use<>> {
    let asks = waiting(tx, id)?;
    Ok(move |project: &str, revision: i64| {
        asks.as_ref().is_some_and(|row| {
            let mut projects = row["projects"].as_array().into_iter().flatten();
            row["revision"].as_i64() > Some(revision) && projects.any(|p| *p == project)
        })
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

    /// A key from before the revision waits until all of it is listed, whoever
    /// reads the store by then. A project that no machine lists never does.
    #[test]
    fn a_kept_key_waits_for_the_whole_listing_of_its_machine() {
        assert_eq!(asks(7, &[]), None);
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT) STRICT")
            .unwrap();
        let tx = db.transaction().unwrap();
        let cursor = Cursor {
            id: "w".into(),
            revision: 7,
            stamp: None,
        };
        let waits = |project, revision| unconfirmed(&tx, "w").unwrap()(project, revision);
        put(&tx, "refined.w", "6").unwrap();
        assert!(!waits("app", 6));
        asked(&tx, "w", &asks(7, &["app", "lib"]).unwrap()).unwrap();
        for _ in 0..2 {
            assert!(waits("app", 6) && waits("lib", 2));
            assert!(!waits("app", 7) && !waits("here", 6));
            pending(&tx, &cursor).unwrap();
        }
        // An edit before that listing asks for less, and takes nothing back.
        asked(&tx, "w", &asks(8, &["app"]).unwrap()).unwrap();
        applied(&tx, &cursor).unwrap();
        assert!(waits("app", 7) && waits("lib", 7) && !waits("here", 7));
        put(&tx, "refined.w", "8").unwrap();
        assert!(!waits("app", 7) && !waits("lib", 2));
        asked(&tx, "w", &asks(9, &["app"]).unwrap()).unwrap();
        assert!(waits("app", 8) && !waits("lib", 8));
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
