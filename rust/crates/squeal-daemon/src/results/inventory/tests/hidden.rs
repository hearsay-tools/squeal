//! 032-1256: a hidden row reads as a withdrawn one, whatever it held.
use super::*;

const FILES: &str = "SELECT * FROM test_file_keys ORDER BY worktree_id,project,path";
const STATES: &str = "SELECT * FROM known_states ORDER BY worktree_id,check_id";

fn dump(db: &Connection, table: &str) -> Vec<Vec<rusqlite::types::Value>> {
    let mut query = db.prepare(table).unwrap();
    let width = query.column_count();
    let row = |r: &rusqlite::Row<'_>| (0..width).map(|i| r.get(i)).collect();
    let rows = query.query_map([], row).unwrap();
    rows.collect::<Result<_>>().unwrap()
}

fn both(db: &Connection) -> [Vec<Vec<rusqlite::types::Value>>; 2] {
    [dump(db, FILES), dump(db, STATES)]
}

fn marker(db: &Connection, wt: &str) -> Option<String> {
    let sql = "SELECT value FROM meta WHERE key='states-marker.'||?";
    db.query_row(sql, [wt], |r| r.get(0)).optional().unwrap()
}

/// Each value of each column that the withdrawal looks at, for two worktrees.
fn everything() -> Connection {
    let db = database();
    withdrawn::hide(&db, false).unwrap();
    let mut id = 0;
    for (n, pending) in [None, Some("queued"), Some("running"), Some("bogus")]
        .into_iter()
        .enumerate()
    {
        for key in [None, Some(K)] {
            for wt in [ROOT, PEER] {
                let sql = "INSERT INTO main.test_file_keys VALUES (?,'app',?,?,?,?)";
                let path = format!("{n}{}.js", key.is_some());
                db.execute(sql, params![wt, path, key, n as i64, pending])
                    .unwrap();
            }
        }
    }
    for kind in ["test", "file", "setup"] {
        for outcome in ["pass", "fail", "skip", "unknown"] {
            for validity in ["current", "pending", "stale", "unknown"] {
                for phase in [None, Some("queued"), Some("running")] {
                    id += 1;
                    let sql = "INSERT INTO checks VALUES (?,?,'app','0.js',?,NULL,NULL,NULL,0,1)";
                    db.execute(sql, params![id, kind, id.to_string()]).unwrap();
                    for wt in [ROOT, PEER] {
                        let sql = "INSERT INTO main.known_states
                            (worktree_id,check_id,outcome,validity,pending_phase,summary)
                            VALUES (?,?,?,?,?,'s')";
                        db.execute(sql, params![wt, id, outcome, validity, phase])
                            .unwrap();
                    }
                }
            }
        }
    }
    db
}

#[test]
fn a_hidden_row_reads_as_a_withdrawn_one() {
    let mut db = everything();
    let before = both(&db);
    let raw =
        |db: &Connection| [FILES, STATES].map(|sql| dump(db, &sql.replace("FROM ", "FROM main.")));
    assert_eq!(before, raw(&db));
    let tx = db.transaction().unwrap();
    let old = marker(&tx, ROOT);
    assert!(super::super::invalidate(&tx, ROOT, None).unwrap());
    assert_ne!(marker(&tx, ROOT), old);
    // Two rows of `meta` instead of all of these.
    assert_eq!(raw(&tx), before);
    let hidden = both(&tx);
    assert_ne!(hidden, before);
    for (hidden, before) in hidden.iter().zip(&before) {
        let peer = |rows: &[Vec<rusqlite::types::Value>]| {
            let of = rusqlite::types::Value::from(PEER.to_owned());
            rows.iter()
                .filter(|r| r[0] == of)
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(peer(hidden), peer(before));
    }
    // The same revision again says nothing new.
    let old = marker(&tx, ROOT);
    assert!(!super::super::invalidate(&tx, ROOT, None).unwrap());
    assert_eq!(marker(&tx, ROOT), old);
    assert!(settle(&tx, ROOT).unwrap());
    assert_eq!(both(&tx), hidden);
    assert_eq!(raw(&tx), hidden);
    assert_ne!(marker(&tx, ROOT), old);
    assert!(!settle(&tx, ROOT).unwrap());
}

#[test]
fn a_kept_row_counts_again_when_the_mark_ends() {
    let mut db = everything();
    let before = both(&db);
    let tx = db.transaction().unwrap();
    super::super::invalidate(&tx, ROOT, None).unwrap();
    let old = marker(&tx, ROOT);
    assert!(withdrawn::end(&tx, ROOT).unwrap());
    assert_eq!(both(&tx), before);
    assert_ne!(marker(&tx, ROOT), old);
    assert!(!withdrawn::end(&tx, ROOT).unwrap());
}

#[test]
fn a_write_to_a_bare_name_fails() {
    let db = everything();
    for sql in [
        "UPDATE main.known_states SET outcome=outcome",
        "DELETE FROM main.known_states",
        "UPDATE main.test_file_keys SET key=NULL",
        "INSERT INTO main.test_file_keys VALUES ('w','p','x','k',1,NULL)",
    ] {
        let error = db.execute(sql, []).unwrap_err().to_string();
        assert!(error.contains("because it is a view"), "{sql}: {error}");
    }
    let version = "PRAGMA temp.schema_version";
    let version: i64 = db.query_row(version, [], |r| r.get(0)).unwrap();
    assert_eq!(version, withdrawn::VIEWS);
}

/// `squeal_store::unsynced`: then no state is current, hidden or not.
#[test]
fn without_a_synced_store_no_state_is_current() {
    let db = everything();
    let before = dump(&db, STATES);
    db.execute_batch("DROP VIEW temp.known_states; DROP VIEW temp.test_file_keys")
        .unwrap();
    withdrawn::hide(&db, true).unwrap();
    let mut expected = before;
    for row in &mut expected {
        for value in row {
            if *value == rusqlite::types::Value::from("current".to_owned()) {
                *value = "unknown".to_owned().into();
            }
        }
    }
    assert_eq!(dump(&db, STATES), expected);
}
