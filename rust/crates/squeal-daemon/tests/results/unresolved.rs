//! 032-737: `unknown-files:<worktree>`, as stable writes it.
use super::{fixture::*, store};
use rusqlite::Connection;
use squeal_daemon::results::Captured;
use squeal_engine::{assembly::Unresolved, outcomes::*};
use squeal_json::{Value, parse};

const DIED: &str = "vitest: Worker exited unexpectedly";

fn record(db: &Connection) -> Vec<Value> {
    let raw = db.query_row(
        "SELECT value FROM meta WHERE key='unknown-files:w'",
        [],
        |r| r.get::<_, String>(0),
    );
    let rows = raw.map_or_else(|_| Value::Null, |raw| parse(&raw).unwrap());
    rows.as_array().map_or_else(Vec::new, |rows| rows.to_vec())
}

fn lost(db: &mut Connection, key: &str, id: &str, timed_out: bool) -> Captured {
    batch(db, "w", key, id, Completion::Lost).leaving(vec![Unresolved {
        file: file(),
        key: Some(key.into()),
        reason: DIED.into(),
        ran: false,
        samples: vec![],
        timed_out,
    }])
}

#[test]
fn an_entry_has_the_members_of_stable_and_goes_with_a_result() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    let died = lost(&mut db, "A", "died", false);
    assert!(
        apply(&mut db, &died).is_empty(),
        "no earlier result, no news"
    );
    let text = r#"{"testFile":{"project":"p","path":"x.js"},"key":"A","reason":"vitest: Worker exited unexpectedly","ran":false,"samples":[],"notRun":null,"revision":2,"at":25}"#;
    assert_eq!(record(&db), [parse(text).unwrap()]);

    let late = lost(&mut db, "A", "late", true);
    apply(&mut db, &late);
    let rows = record(&db);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["cause"], "timeout");

    run(&mut db, "w", "A", "good", &[("t", "fail")]);
    assert!(record(&db).is_empty());
}

#[test]
fn an_entry_of_another_key_or_of_a_file_that_left_is_not_kept() {
    let mut db = store();
    inventory(&mut db, "w", Some("B"));
    // The key moved between the end of the run and this write.
    let moved = lost(&mut db, "A", "moved", false);
    apply(&mut db, &moved);
    assert!(record(&db).is_empty());

    let gone = lost(&mut db, "B", "gone", false);
    apply(&mut db, &gone);
    assert_eq!(record(&db).len(), 1);
    inventory(&mut db, "w", None);
    db.execute(
        "INSERT INTO main.test_file_keys VALUES ('w','q','y.js','C',1,NULL)",
        [],
    )
    .unwrap();
    let mut other = batch(&mut db, "w", "C", "other", Completion::Cancelled(None));
    other = other.leaving(vec![Unresolved {
        file: squeal_store::repos::TestFileRef::new("q", "y.js"),
        key: Some("C".into()),
        reason: "run crashed".into(),
        ran: false,
        samples: vec![],
        timed_out: false,
    }]);
    apply(&mut db, &other);
    let rows = record(&db);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["key"], "C");
}

/// `why` finds the log of the run by this row, and says that an older version
/// made the state without it.
#[test]
fn a_state_that_a_crash_made_unknown_names_its_run() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    run(&mut db, "w", "A", "good", &[("t", "pass")]);
    let died = lost(&mut db, "A", "died", false);
    assert!(!apply(&mut db, &died).is_empty());
    let raw: String = db
        .query_row("SELECT value FROM meta WHERE key='unknown-runs'", [], |r| {
            r.get(0)
        })
        .unwrap();
    let rows = parse(&raw).unwrap();
    assert_eq!(rows[0]["runId"], "died");
    assert_eq!(rows[0]["notRun"], Value::Null);
    let state: (String, i64) = db
        .query_row(
            "SELECT s.summary,s.observed_at FROM known_states s JOIN checks c ON c.id=s.check_id WHERE c.kind='file'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(rows[0]["reason"], state.0.as_str());
    assert_eq!(rows[0]["revision"], state.1);
}

/// 032-767: the store has no key for a test that never gets a result.
#[test]
fn an_entry_without_a_key_stands_while_the_file_has_none() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    let keyless = |db: &mut Connection, id: &str| {
        batch(db, "w", "A", id, Completion::Lost).leaving(vec![Unresolved {
            file: file(),
            key: None,
            reason: "no result of it is saved".into(),
            ran: true,
            samples: vec![],
            timed_out: false,
        }])
    };
    // It got a key before this write.
    let late = keyless(&mut db, "late");
    apply(&mut db, &late);
    assert!(record(&db).is_empty());
    db.execute("UPDATE main.test_file_keys SET key=NULL", [])
        .unwrap();
    let run = keyless(&mut db, "run");
    apply(&mut db, &run);
    let rows = record(&db);
    assert_eq!(rows.len(), 1);
    assert!(rows[0]["key"].is_null());
    assert_eq!(rows[0]["reason"], "no result of it is saved");
}
