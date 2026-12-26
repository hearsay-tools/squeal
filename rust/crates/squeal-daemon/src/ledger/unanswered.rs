//! Row 032-783: what a daemon recorded and did not see through. Its revisions
//! say which files were edited, as in the stable (`bootstrap.ts` `scan`,
//! `handover.ts`), so nothing more is stored for the next start.
use super::{get, refined};
use rusqlite::{Result, Transaction};
use squeal_engine::assembly::Unanswered;
use squeal_json::parse;

/// An older edit keeps its run, but behind the others that waited.
const REVISIONS: usize = 100;
const BYTES: usize = 4 << 20;

/// The newest revisions, the oldest first. Those that an inventory followed
/// matter only where files were left waiting (`owes`).
///
/// A name that is no UTF-8 is not among them: no module or test has one.
pub(crate) fn load(tx: &Transaction<'_>, id: &str, owes: bool) -> Result<Vec<Unanswered>> {
    let refined = refined::read(get(tx, &format!("refined.{id}"))?.as_deref());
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
        let text = row.get_ref(1)?.as_str()?;
        bytes += text.len();
        if listed && !owes || bytes > BYTES {
            break;
        }
        let changes = parse(text).ok();
        let changes = changes.iter().filter_map(|c| c.as_array()).flatten();
        let paths = changes.filter_map(|c| Some(c["path"].as_str()?.as_bytes().to_vec()));
        out.push(Unanswered {
            revision,
            listed,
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

    /// Of revisions 1 to 3 at this marker: the number, and whether it is listed.
    fn found(marker: Option<&str>, owes: bool) -> Vec<(i64, bool)> {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            r#"CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT) STRICT;
            CREATE TABLE revisions(worktree_id TEXT, number INTEGER, changes TEXT) STRICT;
            INSERT INTO revisions VALUES ('w',1,'[{"path":"a"}]'),('w',2,'[]'),
                ('w',3,'[{"path":"b"},{"path":"c"}]'),('other',4,'[{"path":"d"}]')"#,
        )
        .unwrap();
        if let Some(marker) = marker {
            db.execute("INSERT INTO meta VALUES ('refined.w',?)", [marker])
                .unwrap();
        }
        let found = load(&db.transaction().unwrap(), "w", owes).unwrap();
        if let Some(last) = found.last() {
            assert_eq!(last.paths, [b"b", b"c"]);
        }
        found.iter().map(|r| (r.revision, r.listed)).collect()
    }

    #[test]
    fn a_listed_revision_matters_only_where_files_were_left_waiting() {
        assert_eq!(found(Some("3"), false), []);
        assert_eq!(found(Some("1"), false), [(2, false), (3, false)]);
        assert_eq!(found(Some("1"), true), [(1, true), (2, false), (3, false)]);
        // As the stable: without a readable marker everything counts as listed.
        for marker in [None, Some("1.5"), Some("?")] {
            assert_eq!(found(marker, false), [], "{marker:?}");
            assert_eq!(found(marker, true).len(), 3, "{marker:?}");
            assert!(found(marker, true).iter().all(|r| r.1), "{marker:?}");
        }
    }
}
