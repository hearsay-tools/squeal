use rusqlite::Connection;
use squeal_daemon::results;

fn store() -> Connection {
    schema(Connection::open_in_memory().unwrap())
}

fn schema(db: Connection) -> Connection {
    let schema = include_str!("../../../../../test/contracts/store/schema.sql");
    db.execute_batch(
        schema
            .split_once("-- database: store.sqlite")
            .unwrap()
            .1
            .split("-- database: ")
            .next()
            .unwrap(),
    )
    .unwrap();
    db
}

#[test]
fn inventory_cannot_bless_unproven_old_pass() {
    let mut db = store();
    let tx = db.transaction().unwrap();
    tx.execute_batch("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
        VALUES (1,'test','p','x.js','case',0,1);
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity) VALUES ('w',1,'pass','current');
        INSERT INTO main.test_file_keys VALUES ('w','p','x.js','B',1,NULL);").unwrap();
    results::reclassify(&tx, "w", &[]).unwrap();
    assert!(results::load(&tx, "w").unwrap().is_empty());
    let validity: String = tx
        .query_row("SELECT validity FROM known_states", [], |r| r.get(0))
        .unwrap();
    assert_eq!(validity, "stale");
}

mod fixture;
mod setup;
use fixture::*;
use squeal_engine::outcomes::*;

fn text(db: &Connection, sql: &str) -> String {
    db.query_row(sql, [], |r| r.get(0)).unwrap()
}
fn count(db: &Connection, sql: &str) -> i64 {
    db.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn a_survives_peer_overwrite_but_is_not_b_even_at_identical_times() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    let pass = [("x", "pass")];
    run(&mut db, "w", "A", "own", &pass);
    let own = history(&mut db, "w");
    assert_eq!(own[0].1.key.as_deref(), Some("A"));
    inventory(&mut db, "peer", Some("A"));
    run(&mut db, "peer", "A", "peer-A", &pass);
    assert_eq!(text(&db, "SELECT DISTINCT run_id FROM results"), "peer-A");
    assert_eq!(history(&mut db, "w"), own);
    inventory(&mut db, "peer", Some("B"));
    run(&mut db, "peer", "B", "peer-B", &pass);
    inventory(&mut db, "w", Some("B"));
    assert_eq!(
        text(
            &db,
            "SELECT DISTINCT validity FROM known_states WHERE worktree_id='w'"
        ),
        "stale"
    );
    assert_eq!(history(&mut db, "w"), own);
    assert_eq!(history(&mut db, "peer")[0].1.run.run_id, "peer-B");
    inventory(&mut db, "w", Some("A"));
    assert_eq!(
        text(
            &db,
            "SELECT DISTINCT validity FROM known_states WHERE worktree_id='w'"
        ),
        "current"
    );
    inventory(&mut db, "w", None);
    inventory(&mut db, "w", Some("A"));
    assert!(history(&mut db, "w").is_empty());
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM known_states WHERE worktree_id='w'"
        ),
        0
    );
    assert_eq!(history(&mut db, "peer")[0].1.run.run_id, "peer-B");
    assert_eq!(count(&db, "SELECT count(*) FROM results"), 4);
}

#[test]
fn one_missing_failure_with_only_passes_left_is_not_a_hit() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    run(&mut db, "w", "A", "own", &[("z", "pass"), ("a", "fail")]);
    assert_eq!(history(&mut db, "w")[0].1.states.len(), 3);
    db.execute("DELETE FROM main.known_states WHERE outcome='fail'", [])
        .unwrap();
    assert!(history(&mut db, "w").is_empty());
    inventory(&mut db, "w", Some("A"));
    assert_eq!(
        text(&db, "SELECT DISTINCT validity FROM known_states"),
        "stale"
    );
}

#[test]
fn failure_repeat_recovery_retirement_and_loss_after_restart() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    let fail = [("z", "fail"), ("a", "skip")];
    let first = run(&mut db, "w", "A", "first", &fail);
    assert_eq!(first.len(), 1);
    let n = &first[0];
    assert_eq!((n.revision, n.at, n.id), (2, 25, 1));
    assert_eq!(n.transition.kind, Kind::FirstSeenFail);
    assert_eq!(
        n.transition.to_fingerprint.as_ref().unwrap().as_str(),
        Some("Error: oops @ src.js:3:9")
    );
    let known = &history(&mut db, "w")[0].1;
    assert_eq!(known.run.revision, 1);
    assert_eq!(known.run.commit.as_deref(), Some("x.js"));
    assert!(known.run.dirty);
    assert_eq!(known.states[0].outcome, Outcome::Fail);
    assert_eq!(known.states[1].outcome, Outcome::Skip);
    assert_eq!(
        text(
            &db,
            "SELECT location_path FROM results WHERE outcome='fail'"
        ),
        "x.js"
    );
    assert_eq!(
        text(
            &db,
            "SELECT location_path FROM known_states WHERE outcome='fail'"
        ),
        "src.js"
    );
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM results WHERE revision=1 AND recorded_at=25 AND dirty=1"
        ),
        3
    );
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM runs WHERE revision=1 AND started_at=11 AND ended_at=25 AND log_dir='/tmp/log'"
        ),
        1
    );
    inventory(&mut db, "w", Some("B"));
    assert!(run(&mut db, "w", "B", "second", &fail).is_empty());
    assert_eq!(count(&db, "SELECT count(*) FROM failure_texts"), 1);
    assert_eq!(
        text(&db, "SELECT value FROM meta WHERE key='failure-keys:w'"),
        r#"{"test\u0000p\u0000x.js\u0000z":"B"}"#
    );
    assert!(
        text(
            &db,
            "SELECT value FROM meta WHERE key='failure-producers:w'"
        )
        .contains(r#"{"runId":"second","recordedAt":25}"#)
    );
    let recovery = run(&mut db, "w", "B", "third", &[("z", "pass")]);
    assert_eq!(recovery[0].transition.kind, Kind::FailToPass);
    for key in ["failure-keys:w", "failure-producers:w"] {
        assert_eq!(
            text(&db, &format!("SELECT value FROM meta WHERE key='{key}'")),
            "{}"
        );
    }
    assert_eq!(count(&db, "SELECT count(*) FROM results WHERE key='B'"), 2);
    assert_eq!(count(&db, "SELECT count(*) FROM state_born"), 2);
    assert_eq!(count(&db, "SELECT count(*) FROM checks"), 3);
    let before = history(&mut db, "w");
    assert!(run(&mut db, "w", "stale", "old", &fail).is_empty());
    assert_eq!(history(&mut db, "w"), before);
    let lost = batch(&mut db, "w", "B", "lost", Completion::Lost);
    let events = apply(&mut db, &lost);
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|n| n.transition.kind == Kind::ToUnknown));
    let unknown = &history(&mut db, "w")[0].1;
    assert_eq!(unknown.key, None);
    assert_eq!(unknown.run.run_id, "lost");
    assert!(unknown.states.iter().all(|s| s.outcome == Outcome::Unknown));
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM results WHERE run_id IN ('old','lost')"
        ),
        0
    );
}

/// 032-1318. Of a run in doubt the engine tells the failures alone.
#[test]
fn a_failure_beside_unknown_checks_is_stored_without_a_key() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    run(&mut db, "w", "A", "first", &[("x", "fail"), ("y", "pass")]);
    let before = history(&mut db, "w")[0].1.states.clone();
    inventory(&mut db, "w", Some("B"));
    let now = report(&[("x", "pass"), ("y", "fail")]);
    let now = Completion::Report(&now);
    let doubted = edited(&mut db, "w", "B", "doubted", now, &["p"], "", |b| {
        let file = &mut b.files[0];
        file.decision = Decision::Seen;
        for s in &mut file.states {
            if s.outcome != Outcome::Fail {
                (s.outcome, s.summary) = (Outcome::Unknown, Some("in doubt".into()));
            }
        }
        file.transitions = transitions(
            &before,
            &file.states,
            &squeal_keys::volatile::TempRoots::new(&["/tmp"]),
        );
    });
    let events = apply(&mut db, &doubted);
    let kind = |name: &str| {
        let of = |n: &&results::Notification| match &n.transition.check {
            Check::Test(n) => n.to_string_lossy() == name,
            _ => name.is_empty(),
        };
        events.iter().find(of).map(|n| n.transition.kind)
    };
    assert_eq!(kind("x"), Some(Kind::ToUnknown));
    assert_eq!(kind("y"), Some(Kind::PassToFail));
    assert_eq!(kind(""), Some(Kind::ToUnknown));
    assert_eq!(events.len(), 3);
    let known = &history(&mut db, "w")[0].1;
    assert_eq!((&known.key, known.states.len()), (&None, 3));
    let saved = "SELECT count(*) FROM results WHERE run_id='doubted'";
    assert_eq!(count(&db, saved), 0);
    // A start after it, and the run that proves both.
    run(&mut db, "w", "B", "third", &[("x", "fail"), ("y", "pass")]);
    assert_eq!(history(&mut db, "w")[0].1.key.as_deref(), Some("B"));
}

#[test]
fn rollback_retries_the_same_bytes_duplicate_run_never_replaces() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    let b = batch(
        &mut db,
        "w",
        "A",
        "unique",
        Completion::Report(&report(&[("x", "fail")])),
    );
    let before = count(&db, "SELECT count(*) FROM meta");
    db.execute_batch("CREATE TEMP TRIGGER fault AFTER INSERT ON meta WHEN NEW.key='failure-producers:w' BEGIN SELECT RAISE(ABORT,'cut'); END;").unwrap();
    assert!(results::apply(&db.transaction().unwrap(), &b).is_err());
    for table in [
        "runs",
        "checks",
        "results",
        "failure_texts",
        "known_states",
        "transitions",
    ] {
        assert_eq!(count(&db, &format!("SELECT count(*) FROM {table}")), 0);
    }
    assert_eq!(count(&db, "SELECT count(*) FROM meta"), before);
    db.execute_batch("DROP TRIGGER fault").unwrap();
    assert_eq!(apply(&mut db, &b).len(), 1);
    inventory(&mut db, "peer", Some("A"));
    let collision = batch(&mut db, "peer", "A", "unique", Completion::Lost);
    let error = results::apply(&db.transaction().unwrap(), &collision).unwrap_err();
    assert_eq!(
        error.sqlite_error_code(),
        Some(rusqlite::ErrorCode::ConstraintViolation)
    );
    assert_eq!(text(&db, "SELECT worktree_id FROM runs"), "w");
}

#[test]
fn unmade_key_and_project_runner_from_current_environment_only() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    run(&mut db, "w", "A", "own", &[("x", "pass")]);
    let tx = db.transaction().unwrap();
    tx.execute("UPDATE main.test_file_keys SET pending='queued'", [])
        .unwrap();
    results::reclassify(&tx, "w", &[]).unwrap();
    assert_eq!(
        text(&tx, "SELECT DISTINCT validity FROM known_states"),
        "current"
    );
    tx.execute("UPDATE main.test_file_keys SET key='B'", [])
        .unwrap();
    results::reclassify(&tx, "w", &[]).unwrap();
    assert_eq!(
        text(
            &tx,
            "SELECT DISTINCT validity || ':' || pending_phase FROM known_states"
        ),
        "pending:queued"
    );
    tx.execute_batch(
        r#"UPDATE main.test_file_keys SET key=NULL,pending=NULL;
        INSERT INTO environments VALUES ('abc','{"project":"p","runnerName":"node:test"}',1);
        INSERT INTO worktree_environment_hashes VALUES ('w','p','abc',1);
        INSERT INTO meta VALUES ('runners:w','[{"project":"old","runner":"jest"}]');"#,
    )
    .unwrap();
    results::reclassify(&tx, "w", &[]).unwrap();
    assert_eq!(
        text(&tx, "SELECT DISTINCT validity FROM known_states"),
        "stale"
    );
    assert_eq!(
        text(&tx, "SELECT value FROM meta WHERE key='runners:w'"),
        r#"[{"project":"old","runner":"jest"},{"project":"p","runner":"node:test"}]"#
    );
}

mod collision;
mod cutover;
mod evidence;
mod legacy;
mod legacy_steps;
mod live;
mod unresolved;

fn meta(db: &Connection, key: &str) -> squeal_json::Value {
    let raw: String = db
        .query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .unwrap();
    squeal_json::parse(&raw).unwrap()
}

#[test]
fn shared_flips_compare_the_replaced_check_not_local_transitions() {
    use squeal_json::object;
    let mut db = store();
    for wt in ["w", "peer"] {
        inventory(&mut db, wt, Some("K"));
    }
    let x = "test\0p\0x.js\0x";
    let y = "test\0p\0x.js\0y";
    run(&mut db, "w", "K", "first", &[("x", "pass"), ("y", "fail")]);
    let replacement = batch(
        &mut db,
        "peer",
        "K",
        "second",
        Completion::Report(&report(&[("x", "fail"), ("y", "pass")])),
    );
    {
        let tx = db.transaction().unwrap();
        results::apply(&tx, &replacement).unwrap();
        assert_eq!(meta(&tx, "flaky-checks")[x]["to"], "fail");
        tx.rollback().unwrap();
    }
    assert_eq!(text(&db, "SELECT DISTINCT run_id FROM results"), "first");
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM meta WHERE key IN ('flaky-checks','failure-keys:peer','failure-producers:peer','failed-run-loads')"
        ),
        0
    );
    apply(&mut db, &replacement);
    let notes = meta(&db, "flaky-checks");
    assert_eq!(
        notes[x],
        object! {"key"=>"K", "from"=>"pass", "to"=>"fail", "fromWorktreeId"=>"w", "toWorktreeId"=>"peer", "at"=>25}
    );
    assert_eq!(notes[y]["noEarlierPass"].as_bool(), Some(true));
    assert_eq!(
        notes[y]["failure"],
        text(&db, "SELECT summary FROM failure_texts").as_str()
    );
    assert!(run(&mut db, "w", "K", "third", &[("x", "pass"), ("y", "fail")]).is_empty());
    let recovered = meta(&db, "flaky-checks");
    assert_eq!(recovered[x]["fromWorktreeId"], "peer");
    assert_eq!(recovered[x]["to"], "pass");
    assert!(recovered[x].get("noEarlierPass").is_none());
    db.execute_batch(r#"INSERT INTO meta VALUES('observedStartup.p','["startup"]');"#)
        .unwrap();
    run(&mut db, "peer", "K", "fourth", &[("x", "fail")]);
    assert_eq!(meta(&db, "flaky-checks"), recovered);
    db.execute_batch(
        r#"INSERT INTO worktree_environment_hashes VALUES ('w','p','hash',1);
        INSERT INTO environment_walks VALUES ('p','hash','["startup"]','[]',X'',1);"#,
    )
    .unwrap();
    run(&mut db, "w", "K", "fifth", &[("x", "pass"), ("z", "pass")]);
    run(&mut db, "w", "K", "sixth", &[("z", "fail")]);
    assert_eq!(meta(&db, "flaky-checks")["test\0p\0x.js\0z"]["to"], "fail");
}
