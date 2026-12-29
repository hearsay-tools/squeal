//! Status attributes a failure at its saved key. `why` still reads the entire history.

use rusqlite::Connection;
use squeal_json::{Value, object};
use squeal_keys::volatile::{TempRoots, VtPattern};
use squeal_states::{
    FingerprintRules, known_failures, results::results_for_check, states::read_worktree_states,
};
use squeal_store::{StoreError, StoreKind, read};

fn failure(change: &str, check_history: bool) -> Result<Value, StoreError> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let db = Connection::open(&path).unwrap();
    let (schema, _) = include_str!("../../../../test/contracts/store/schema.sql")
        .split_once("-- database: code.sqlite")
        .unwrap();
    db.execute_batch("PRAGMA synchronous=OFF").unwrap();
    db.execute_batch(schema).unwrap();
    // The other key is newer, with the same producer. A sibling test shares the saved key.
    db.execute_batch(r#"
        INSERT INTO checks VALUES (1,'test','p','a.ts','one',NULL,NULL,NULL,0,1),
                                  (2,'test','p','a.ts','two',NULL,NULL,NULL,0,1);
        INSERT INTO known_states(worktree_id,check_id,outcome,validity,observed_at,commit_sha,
          origin_kind,location_path,location_line,location_column,fingerprint)
          VALUES ('wt',1,'fail','current',7,'sha','own','src.ts',3,4,'fp');
        INSERT INTO failure_texts VALUES ('text',NULL,
          '[{"location":{"path":"src.ts","line":3,"column":4},"stack":"at src.ts:3:4\nat a.ts:8:9"}]');
        INSERT INTO results VALUES
          (1,'saved','fail',1,NULL,NULL,NULL,'fp','text','wt',7,'sha',0,'run',10,10),
          (1,'other','fail',1,NULL,NULL,NULL,'fp',NULL,'wt',7,'sha',0,'run',10,10),
          (2,'saved','fail',1,NULL,NULL,NULL,'fp',NULL,'wt',7,'sha',0,'run',10,10);
        INSERT INTO meta VALUES
          ('failure-keys:wt','{"test\u0000p\u0000a.ts\u0000one":"saved"}'),
          ('failure-producers:wt','{"test\u0000p\u0000a.ts\u0000one":{"runId":"run","recordedAt":10}}');
    "#).unwrap();
    db.execute_batch(change).unwrap();
    drop(db);
    read(&path, StoreKind::Main, |s| {
        let states = read_worktree_states(s, "wt")?;
        let rules = FingerprintRules {
            roots: TempRoots::new(&["/tmp"]),
            vt: VtPattern::Node22,
        };
        if check_history {
            let history = results_for_check(s, &states.notable[0].check)?;
            assert_eq!(history.len(), 2);
            assert_eq!(history[0].key, "other");
            assert_eq!(history[1].key, "saved");
        }
        let mut failures = known_failures(s, "wt", &states.notable, 9, &rules)?;
        assert_eq!(failures.len(), 1);
        Ok(Value::Object(failures.remove(0).json))
    })
}

#[test]
fn exact_failure_keeps_producer_and_frame_checks_separate() {
    let valid = failure("", true).unwrap();
    assert_eq!(
        valid["recorded"],
        object! {
            "worktreeId" => "wt", "worktreeRoot" => Value::Null, "revision" => 7i64,
            "recordedAt" => 10i64, "loadPerCpu" => Value::Null, "noEarlierPass" => true
        }
    );
    assert_eq!(
        valid["testFileFrame"],
        object! {"path" => "a.ts", "line" => 8i64, "column" => 9i64}
    );
    for field in [
        "run_id='wrong'",
        "recorded_at=11",
        "commit_sha=NULL",
        "revision=8",
        "worktree_id='peer'",
        "fingerprint='different'",
        "outcome='pass'",
    ] {
        let sql = format!("UPDATE results SET {field} WHERE check_id=1 AND key='saved'");
        let unknown = failure(&sql, false).unwrap();
        assert_eq!(unknown["outcome"], "fail");
        assert_eq!(unknown["recordedUnknown"], Value::from(true), "{field}");
        assert!(unknown.get("recorded").is_none());
        if field == "outcome='pass'" {
            assert!(unknown.get("testFileFrame").is_none());
        } else {
            assert_eq!(unknown["testFileFrame"], valid["testFileFrame"]);
        }
    }
}

#[test]
fn missing_failure_evidence_never_uses_another_row() {
    for (sql, frame) in [
        (
            "DELETE FROM results WHERE check_id=1 AND key='saved'",
            false,
        ),
        ("DELETE FROM meta WHERE key='failure-keys:wt'", false),
        (
            "UPDATE meta SET value='{}' WHERE key='failure-producers:wt'",
            true,
        ),
    ] {
        let unknown = failure(sql, false).unwrap();
        assert_eq!(unknown["recordedUnknown"], Value::from(true));
        assert!(unknown.get("recorded").is_none());
        assert_eq!(unknown.get("testFileFrame").is_some(), frame);
    }
}

#[test]
fn failure_key_still_surfaces_damaged_rows_even_without_producer() {
    let without_producer = "DELETE FROM meta WHERE key='failure-producers:wt';
                            UPDATE known_states SET location_path=NULL;";
    let bad_outcome = format!(
        "{without_producer}
        UPDATE results SET outcome='broken' WHERE key='saved' AND check_id=1"
    );
    assert!(
        matches!(failure(&bad_outcome, false), Err(StoreError::Decode {column, ..}) if column == "outcome")
    );
    let bad_json = format!("{without_producer} UPDATE failure_texts SET errors='{{'");
    assert!(
        matches!(failure(&bad_json, false), Err(StoreError::Json {column, ..}) if column == "errors")
    );
}

#[test]
fn status_skips_damaged_unrelated_history_but_why_still_reads_it() {
    let damage = "UPDATE results SET outcome='broken' WHERE key='other'";
    assert_eq!(failure(damage, false).unwrap(), failure("", false).unwrap());
    assert!(
        matches!(failure(damage, true), Err(StoreError::Decode {column, ..}) if column == "outcome")
    );
}

#[test]
fn damaged_key_keeps_lossy_text_matching() {
    let sql =
        "UPDATE meta SET value=replace(value,'saved',char(65533)) WHERE key='failure-keys:wt';
               UPDATE results SET key=CAST(x'ff' AS TEXT) WHERE key='saved';
               UPDATE known_states SET location_path=NULL";
    let row = failure(sql, false).unwrap();
    assert_eq!(row["recorded"]["recordedAt"], Value::from(10i64));
}
