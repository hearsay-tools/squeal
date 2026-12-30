//! Row 032-783: what a daemon recorded and did not see through. Its revisions
//! say which files were edited, as in the stable (`bootstrap.ts` `scan`,
//! `handover.ts`).
//!
//! Row 032-885: a clean stop marks each file that waits (`journal/owed.rs`). A
//! kill marks none, so one number per worktree says since which revision not
//! every test has run. The stable marks each file at each edit instead.
use super::{Cursor, get, key, put, refined};
use rusqlite::{Result, Transaction};
use squeal_engine::{assembly::Unanswered, paths::validate};
use squeal_json::parse;

/// An older edit keeps its run, but behind the others that waited.
const REVISIONS: usize = 100;
const BYTES: usize = 4 << 20;

const SINCE: &str = "unfinished";

/// With each inventory, in its transaction: `before` is the last revision that
/// an inventory followed until now. While work of earlier ones is left
/// (`unfinished`) the number stays.
pub(crate) fn note(
    tx: &Transaction<'_>,
    cursor: &Cursor,
    before: Option<i64>,
    unfinished: bool,
) -> Result<()> {
    let name = key(&cursor.id, SINCE);
    let next = before.unwrap_or(cursor.revision).to_string();
    match get(tx, &name)? {
        Some(last) if unfinished || last == next => Ok(()),
        _ => put(tx, &name, &next),
    }
}

/// A clean stop, whose files are marked one by one.
pub(crate) fn settled(tx: &Transaction<'_>, id: &str) -> Result<()> {
    tx.execute("DELETE FROM meta WHERE key=?", [key(id, SINCE)])?;
    Ok(())
}

/// The newest revisions, the oldest first. Those that were seen through matter
/// only where files were left waiting (`owes`).
///
/// A name that is no UTF-8 is not among them: no module or test has one. Nor is
/// one from outside the worktree, which 0.1.812 recorded (032-1253).
pub(crate) fn load(tx: &Transaction<'_>, id: &str, owes: bool) -> Result<Vec<Unanswered>> {
    let refined = refined::read(get(tx, &format!("refined.{id}"))?.as_deref());
    let since = get(tx, &key(id, SINCE))?.and_then(|n| n.parse().ok());
    let mut query = tx
        .prepare("SELECT number,changes FROM revisions WHERE worktree_id=? ORDER BY number DESC")?;
    let mut rows = query.query([id])?;
    let mut out = vec![];
    let mut bytes = 0;
    while out.len() < REVISIONS
        && let Some(row) = rows.next()?
    {
        let revision: i64 = row.get(0)?;
        #[allow(clippy::cast_precision_loss)] // As in `refined::write`.
        let listed = refined.is_none_or(|n| n >= revision as f64);
        let all = !listed || since.is_some_and(|n: i64| n < revision);
        let text = row.get_ref(1)?.as_str()?;
        bytes += text.len();
        if !all && !owes || bytes > BYTES {
            break;
        }
        let changes = parse(text).ok();
        let changes = changes.iter().filter_map(|c| c.as_array()).flatten();
        let paths = changes.filter_map(|c| Some(c["path"].as_str()?.as_bytes().to_vec()));
        let paths = paths.filter(|name| validate(name).is_ok());
        out.push(Unanswered {
            revision,
            all,
            paths: paths.collect(),
        });
    }
    out.reverse();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    /// Of revisions 1 to 3 at this marker: the number, and its `all`.
    fn found(marker: Option<&str>, since: Option<&str>, owes: bool) -> Vec<(i64, bool)> {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            r#"CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT) STRICT;
            CREATE TABLE revisions(worktree_id TEXT, number INTEGER, changes TEXT) STRICT;
            INSERT INTO revisions VALUES ('w',1,'[{"path":"a"}]'),('w',2,'[]'),
                ('w',3,'[{"path":"b"},{"path":"../out.cjs"},{"path":"c"}]'),('other',4,'[{"path":"d"}]')"#,
        )
        .unwrap();
        if let Some(marker) = marker {
            db.execute("INSERT INTO meta VALUES ('refined.w',?)", [marker])
                .unwrap();
        }
        if let Some(since) = since {
            db.execute(
                "INSERT INTO meta VALUES ('dev.ledger.w.unfinished',?)",
                [since],
            )
            .unwrap();
        }
        let found = load(&db.transaction().unwrap(), "w", owes).unwrap();
        if let Some(last) = found.last() {
            assert_eq!(last.paths, [b"b", b"c"]);
        }
        found.iter().map(|r| (r.revision, r.all)).collect()
    }

    #[test]
    fn a_listed_revision_matters_only_where_files_were_left_waiting() {
        assert_eq!(found(Some("3"), None, false), []);
        assert_eq!(found(Some("1"), None, false), [(2, true), (3, true)]);
        assert_eq!(
            found(Some("1"), None, true),
            [(1, false), (2, true), (3, true)]
        );
        // As the stable: without a readable marker everything counts as listed.
        for marker in [None, Some("1.5"), Some("?")] {
            assert_eq!(found(marker, None, false), [], "{marker:?}");
            assert_eq!(found(marker, None, true).len(), 3, "{marker:?}");
            assert!(found(marker, None, true).iter().all(|r| !r.1), "{marker:?}");
        }
    }

    #[test]
    fn a_listed_revision_that_a_kill_left_unfinished_matters_for_every_file() {
        assert_eq!(found(Some("3"), Some("3"), false), []);
        assert_eq!(found(Some("3"), Some("1"), false), [(2, true), (3, true)]);
        assert_eq!(
            found(Some("3"), Some("2"), true),
            [(1, false), (2, false), (3, true)]
        );
        assert_eq!(found(Some("2"), Some("?"), false), [(3, true)]);
    }

    #[test]
    fn the_number_stays_while_work_is_left() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT) STRICT")
            .unwrap();
        let tx = db.transaction().unwrap();
        let at = |revision| Cursor {
            id: "w".into(),
            revision,
            stamp: None,
        };
        let since = || get(&tx, &key("w", SINCE)).unwrap();
        for (revision, before, unfinished, expected) in [
            (4, None, false, "4"),
            (5, Some(4), true, "4"),
            (6, Some(5), true, "4"),
            (7, Some(6), false, "6"),
        ] {
            note(&tx, &at(revision), before, unfinished).unwrap();
            assert_eq!(since().as_deref(), Some(expected), "{revision}");
        }
        settled(&tx, "w").unwrap();
        assert_eq!(since(), None);
        note(&tx, &at(8), Some(7), true).unwrap();
        assert_eq!(since().as_deref(), Some("7"));
    }
}
