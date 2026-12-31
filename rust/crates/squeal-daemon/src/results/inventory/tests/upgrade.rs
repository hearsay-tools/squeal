//! 032-1108. Use the real writer, including the digest for an old-key lookup.
use super::*;
use crate::results::{apply, dormant, load, stored, upgrade::apply as upgrade};

const RUST: &str = "0123456789abcdef0123456789abcdef-1";
const STABLE: &str = "01234567-89ab-4cde-8567-89abcdef0123";

fn save(tx: &Transaction<'_>, run: &str, remote: bool) {
    let mut batch = late("idle.js").with_run(run);
    let c = &mut batch.changes[0];
    c.remote = remote.then(|| "fake".into());
    batch.selection = to_string(&Value::Array(vec![stored::recorded(
        &c.file,
        [(K, c.states.as_slice())].into_iter(),
        false,
    )]));
    apply(tx, &batch).unwrap();
}

fn hit(tx: &Transaction<'_>, wt: &str) -> bool {
    !dormant::lookup(tx, wt, &[(TestFileRef::new("app", "idle.js"), K.into())])
        .unwrap()
        .is_empty()
}

#[test]
fn a_remote_pass_and_its_inherited_copy_are_owed_even_after_a_kill() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    for wt in [ROOT, PEER] {
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES (?,'app','idle.js',?,3,NULL)",
            [wt, K],
        )
        .unwrap();
    }
    save(&tx, RUST, true);
    let found =
        dormant::lookup(&tx, PEER, &[(TestFileRef::new("app", "idle.js"), K.into())]).unwrap();
    assert_eq!(found.len(), 1);
    dormant::adopt(&tx, PEER, &found, 4, 100).unwrap();
    tx.commit().unwrap();
    let tx = db.transaction().unwrap();
    upgrade(&tx, false).unwrap();
    tx.rollback().unwrap(); // Lost before commit.
    let tx = db.transaction().unwrap();
    assert!(hit(&tx, "new"));
    upgrade(&tx, false).unwrap();
    tx.commit().unwrap();
    let tx = db.transaction().unwrap();
    assert!(!hit(&tx, "new"), "an old pass reached a new worktree");
    for wt in [ROOT, PEER] {
        let known = load(&tx, wt).unwrap();
        assert_eq!(known.len(), 1);
        assert_ne!(known[0].1.key.as_deref(), Some(K));
        assert_eq!(keys(&tx, wt), [row("idle.js", None, 3, Some("queued"))]);
        assert!(states(&tx, wt).iter().all(|s| s.1 == "pending"));
    }
}

#[test]
fn only_the_first_open_decides_and_a_second_upgrade_keeps_the_replacement() {
    for witness in ["local", "failed", "machine", "configured", "stable"] {
        let mut db = database();
        let tx = db.transaction().unwrap();
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES ('root','app','idle.js',?,3,NULL)",
            [K],
        )
        .unwrap();
        save(&tx, RUST, false);
        if witness == "machine" {
            tx.execute(
                "INSERT INTO meta VALUES('remote-machine:hash:box','{}')",
                [],
            )
            .unwrap();
        }
        if matches!(witness, "failed" | "stable") {
            let id = if witness == "stable" { STABLE } else { RUST };
            tx.execute("INSERT INTO meta VALUES ('failed-run-remotes',json_object(?,json_object('file','fake')))",[id]).unwrap();
        }
        upgrade(&tx, witness == "configured").unwrap();
        let keep = matches!(witness, "local" | "stable");
        assert_eq!(hit(&tx, "new"), keep, "{witness}");
        assert_eq!(keys(&tx, ROOT)[0].1.is_some(), keep, "{witness}");
        tx.commit().unwrap();
        let tx = db.transaction().unwrap();
        if !keep {
            tx.execute("UPDATE main.test_file_keys SET key=?,pending=NULL", [K])
                .unwrap();
            save(&tx, "0123456789abcdef0123456789abcdef-2", true);
        }
        upgrade(&tx, true).unwrap();
        assert!(hit(&tx, "new"), "{witness}");
    }
}

#[test]
fn a_stable_run_stays_even_in_a_configured_clone() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO main.test_file_keys VALUES ('root','app','idle.js',?,3,NULL)",
        [K],
    )
    .unwrap();
    save(&tx, STABLE, true);
    upgrade(&tx, true).unwrap();
    assert_eq!(load(&tx, ROOT).unwrap()[0].1.key.as_deref(), Some(K));
    assert!(hit(&tx, "new"));
}

#[test]
fn a_told_failure_is_neither_a_recovery_nor_news_again() {
    use squeal_engine::outcomes::{Failure, transitions};
    use squeal_keys::{failure::failure_text, volatile::TempRoots};
    let mut db = database();
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO main.test_file_keys VALUES ('root','app','idle.js',?,3,NULL)",
        [K],
    )
    .unwrap();
    let mut b = late("idle.js").with_run(RUST);
    let change = &mut b.changes[0];
    let t = &mut change.states[1];
    t.outcome = Outcome::Fail;
    t.fingerprint = Some("same".into());
    t.summary = Some("broken".into());
    change.failures.insert(
        t.check.clone(),
        Failure {
            text: failure_text(t.summary.as_ref(), &[]).unwrap().into(),
            location: None,
        },
    );
    let roots = TempRoots::new(&["/tmp"]);
    change.transitions = transitions(&[], &change.states, &roots);
    assert_eq!(apply(&tx, &b).unwrap().len(), 1);
    tx.execute("INSERT INTO consumer_views SELECT worktree_id,'session','agent',check_id,outcome,fingerprint,100 FROM known_states WHERE outcome='fail'",[]).unwrap();
    upgrade(&tx, true).unwrap();
    let known = load(&tx, ROOT).unwrap();
    assert_eq!(known.len(), 1);
    assert!(known[0].1.key.is_none());
    b.changes[0].transitions = transitions(&known[0].1.states, &b.changes[0].states, &roots);
    tx.execute("UPDATE main.test_file_keys SET key=?,pending=NULL", [K])
        .unwrap();
    assert!(
        apply(&tx, &b.with_run("0123456789abcdef0123456789abcdef-2"))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        tx.query_row("SELECT count(*) FROM transitions", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert!(
        tx.prepare("SELECT 1 FROM consumer_views WHERE outcome='fail' AND fingerprint='same'")
            .unwrap()
            .exists([])
            .unwrap()
    );
}

#[test]
fn older_and_other_machine_keys_go_too_but_unrelated_checks_stay() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO main.test_file_keys VALUES ('root','app','idle.js',?,3,NULL)",
        [K],
    )
    .unwrap();
    save(&tx, RUST, true);
    let mut b = late("idle.js").with_run("0123456789abcdef0123456789abcdef-2");
    let c = &mut b.changes[0];
    c.key = Some("new".into());
    c.other = Some(("routed".into(), c.states.clone()));
    apply(&tx, &b).unwrap();
    assert!(hit(&tx, "new"));
    tx.execute(
        "INSERT INTO checks VALUES(100,'lint','app','idle.js','t',NULL,NULL,NULL,0,1)",
        [],
    )
    .unwrap();
    tx.execute("INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES (100,'lint','pass',1,'root',3,0,?,100,100)",[RUST]).unwrap();
    upgrade(&tx, true).unwrap();
    assert!(!hit(&tx, "new"));
    assert_eq!(
        tx.query_row("SELECT group_concat(key) FROM results", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "lint"
    );
}

#[test]
fn two_worktrees_opening_together_have_one_decision() {
    use rusqlite::TransactionBehavior::Immediate;
    use std::{sync::Barrier, thread};
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("clone.sqlite");
    let mut db = Connection::open(&path).unwrap();
    let sql = include_str!("../../../../../../../test/contracts/store/schema.sql");
    db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
        .unwrap();
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO main.test_file_keys VALUES ('root','app','idle.js',?,3,NULL)",
        [K],
    )
    .unwrap();
    save(&tx, RUST, true);
    tx.commit().unwrap();
    let barrier = Barrier::new(2);
    let open = || {
        let mut db = Connection::open(&path).unwrap();
        barrier.wait();
        let tx = db.transaction_with_behavior(Immediate).unwrap();
        upgrade(&tx, true).unwrap();
        let first = keys(&tx, ROOT)[0].1.is_none();
        if first {
            tx.execute("UPDATE main.test_file_keys SET key=?,pending=NULL", [K])
                .unwrap();
            save(&tx, "0123456789abcdef0123456789abcdef-2", true);
        }
        tx.commit().unwrap();
        first
    };
    thread::scope(|s| {
        let other = s.spawn(open);
        assert_ne!(open(), other.join().unwrap());
    });
    assert!(hit(&db.transaction().unwrap(), "new"));
}

#[test]
fn a_missing_run_is_not_signed_back_into_existence() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO main.test_file_keys VALUES ('root','app','idle.js',?,3,NULL)",
        [K],
    )
    .unwrap();
    save(&tx, RUST, true);
    tx.execute_batch("CREATE TEMP TABLE saved AS SELECT * FROM runs; DELETE FROM runs;")
        .unwrap();
    upgrade(&tx, false).unwrap();
    assert!(load(&tx, ROOT).unwrap().is_empty());
    assert_eq!(keys(&tx, ROOT), [row("idle.js", None, 3, Some("queued"))]);
    assert!(states(&tx, ROOT).iter().all(|s| s.1 == "pending"));
    tx.execute("INSERT INTO runs SELECT * FROM saved", [])
        .unwrap();
    assert!(load(&tx, ROOT).unwrap().is_empty());
}

#[test]
fn a_broken_pool_file_cannot_make_the_one_time_decision_local() {
    use squeal_remote::daemon_lane::configured_remote;
    use std::{fs, os::unix::fs::PermissionsExt};
    let tmp = tempfile::tempdir().unwrap();
    let common = tmp.path();
    fs::write(common.join("config"), "[remote \"origin\"]\nurl = here\n").unwrap();
    let pools = common.join("pools.json");
    let configured = || configured_remote(common, pools.clone());
    let valid = r#"{"repositories":{"here":{"target":"box"}}}"#;
    let other = r#"{"repositories":{"other":{"target":"box"}}}"#;
    let check = |drop| {
        let mut db = database();
        let tx = db.transaction().unwrap();
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES ('root','app','idle.js',?,3,NULL)",
            [K],
        )
        .unwrap();
        save(&tx, RUST, false);
        upgrade(&tx, configured()).unwrap();
        assert_eq!(!hit(&tx, "new"), drop);
        tx.commit().unwrap();
        let tx = db.transaction().unwrap();
        if drop {
            tx.execute("UPDATE main.test_file_keys SET key=?,pending=NULL", [K])
                .unwrap();
            save(&tx, "0123456789abcdef0123456789abcdef-2", false);
        }
        if pools.exists() {
            fs::remove_file(&pools).unwrap();
        }
        fs::write(&pools, valid).unwrap();
        let repaired = configured();
        assert!(repaired);
        upgrade(&tx, repaired).unwrap();
        assert!(hit(&tx, "new"));
    };
    check(false); // Missing file.
    for (text, drop) in [
        (other, false),
        (r#"{"repositories":{"other":false}}"#, false),
        ("{", true),
        (r#"{"repositories":{"here":false}}"#, true),
        (r#"{"repositories":{"here":{"stack":["gone"]}}}"#, true),
        (r#"{"pools":{"bad":false}}"#, true),
    ] {
        fs::write(&pools, text).unwrap();
        check(drop);
    }
    fs::write(&pools, other).unwrap();
    fs::set_permissions(&pools, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::File::open(&pools).is_err() {
        // Root can still open it.
        check(true);
    }
}

#[test]
fn a_guest_omission_is_recorded_beside_the_set_and_does_not_change_its_digest() {
    let batch = late("output.js");
    let c = &batch.changes[0];
    let record =
        |ignored| stored::recorded(&c.file, [(K, c.states.as_slice())].into_iter(), ignored);
    let noted = record(true);
    let ordinary = record(false);
    assert_eq!(noted["ignoredComputed"].as_bool(), Some(true));
    assert!(ordinary.get("ignoredComputed").is_none());
    assert_eq!(ordinary["sets"], noted["sets"]);
    assert_eq!(TestFileRef::from_json(&noted).as_ref(), Some(&c.file));
    assert_eq!(
        stored::recorded(&c.file, std::iter::empty(), true),
        c.file.json()
    );
}

#[path = "reset.rs"]
mod reset;
