use squeal_code_pass::{pass::*, store::*};
use squeal_keys::files::ObjectFormat;

fn policy() -> Policy {
    Policy {
        threshold: 1,
        ..Default::default()
    }
}
fn change(pass: &mut Pass, path: &str, text: &str, rev: i64) {
    pass.update(
        path,
        Some(Source::bytes(text.as_bytes(), ObjectFormat::Sha1)),
        rev,
    );
}
fn run(pass: &mut Pass, db: &Store, rev: i64, text: &str) -> Report {
    pass.run(db, &policy(), rev, rev * 100, |_| {
        assert!(db.connection().is_autocommit());
        Read::Bytes(text.as_bytes().into())
    })
    .unwrap()
    .unwrap()
}
#[test]
fn edit_rename_delete_and_recount() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut pass = Pass::new("w", ObjectFormat::Sha1);
    let first = "function f(){return 1}";
    change(&mut pass, "a.ts", first, 1);
    let seed = run(&mut pass, &db, 1, first);
    assert_eq!((seed.mode, seed.transitions), ("first", 0));
    let edited = "function f(){return a && b}";
    change(&mut pass, "a.ts", edited, 2);
    let edit = run(&mut pass, &db, 2, edited);
    assert_eq!(edit.transitions, 1);
    let id = &edit.edited[0];
    assert_eq!(
        db.edit("w", id, Measure::Complexity).unwrap(),
        Some((2, 200))
    );
    assert_eq!(db.history("w", id).unwrap()[0].kind, "pass-to-fail");
    pass.update("a.ts", None, 3);
    let renamed = "function g(){return a && b}";
    change(&mut pass, "b.ts", renamed, 3);
    pass.part_files = 1;
    let moved = run(&mut pass, &db, 3, renamed);
    assert_eq!(moved.moves.len(), 1);
    assert_eq!(moved.transitions, 0);
    let new = &moved.moves[0].1;
    assert_eq!(db.history("w", new).unwrap().len(), 1);
    assert_eq!(
        db.edit("w", new, Measure::Complexity).unwrap(),
        Some((2, 200))
    );
    pass.update("b.ts", None, 4);
    let removed = run(&mut pass, &db, 4, "");
    assert_eq!(removed.transitions, 1);
    assert_eq!(db.history("w", new).unwrap()[1].kind, "removed");
    assert!(db.states("w", "b.ts").unwrap().is_empty());
}

#[test]
fn cleanup_abort_keeps_retries_at_the_published_revision() {
    for (read, deadline) in [
        (Read::Moved, None),
        (Read::Failed("broken".into()), Some(5000)),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let db = Store::create_scratch(dir.path()).unwrap();
        let mut pass = Pass::new("w", ObjectFormat::Sha1);
        let text = "function f(){ return 1 }";
        change(&mut pass, "foo.ts", text, 1);
        // First fills stage states, not file rows. Give the failing read a
        // sibling with a state so that cleanup really runs and can abort.
        let sibling = "function g(){ return 2 }";
        change(&mut pass, "ok.ts", sibling, 1);
        db.connection()
            .execute_batch(
                "CREATE TEMP TRIGGER interrupt BEFORE DELETE ON states
                 WHEN OLD.worktree_id = 'w recount'
                 BEGIN SELECT RAISE(ABORT, 'cleanup interrupted'); END;",
            )
            .unwrap();
        let mut read = Some(read);
        let err = pass
            .run(&db, &policy(), 1, 0, |path| match path {
                "ok.ts" => Read::Bytes(sibling.as_bytes().into()),
                "foo.ts" => read.take().unwrap(),
                _ => panic!("unexpected path: {path}"),
            })
            .unwrap_err();
        let RunError::Cleanup { report, source } = err else {
            panic!("expected a committed pass: {err}");
        };
        assert_eq!(report.revision, 1);
        assert_eq!(report.retry_at, deadline);
        assert!(source.to_string().contains("cleanup interrupted"));
        assert_eq!(db.files("w").unwrap().len(), 2);
        assert!(db.files("w recount").unwrap().is_empty());
        for tree in ["w", "w recount"] {
            assert_eq!(db.states(tree, "ok.ts").unwrap().len(), 1);
        }
        db.connection()
            .execute_batch("DROP TRIGGER interrupt")
            .unwrap();
        if deadline.is_some() {
            assert!(
                pass.run(&db, &policy(), 1, 1, |_| panic!())
                    .unwrap()
                    .is_none()
            );
        }
        let mut reads = 0;
        let retry = pass
            .run(&db, &policy(), 1, deadline.unwrap_or(250), |path| {
                assert_eq!(path, "foo.ts");
                reads += 1;
                Read::Bytes(text.as_bytes().into())
            })
            .unwrap();
        assert_eq!(retry.unwrap().counted, 1);
        assert_eq!(reads, 1);
        assert_eq!(db.states("w", "foo.ts").unwrap().len(), 1);
    }
}

#[test]
fn retries_are_per_blob_and_quiet_on_a_failed_seed() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut pass = Pass::new("w", ObjectFormat::Sha1);
    let text = "const f=()=>a||b";
    change(&mut pass, "a.ts", text, 1);
    for (time, next) in [(0, Some(5000)), (5000, Some(65000)), (65000, None)] {
        let result = pass
            .run(&db, &policy(), 1, time, |_| {
                Read::Failed("broken\ntrace".into())
            })
            .unwrap()
            .unwrap();
        assert_eq!(result.retry_at, next);
        assert!(
            pass.run(&db, &policy(), 1, time + 1, |_| panic!())
                .unwrap()
                .is_none()
        );
    }
    assert_eq!(
        db.meta("uncountable:w").unwrap().unwrap(),
        format!(
            r#"{{"a.ts":{{"blob":"{}","attempts":3,"retryAt":null,"error":"broken","quiet":true}}}}"#,
            db.files("w").unwrap()[0].blob
        )
    );
    let mut other = Pass::new("other", ObjectFormat::Sha1);
    change(&mut other, "same.ts", text, 1);
    run(&mut other, &db, 1, text);
    let adopted = pass
        .run(&db, &policy(), 1, 65002, |_| panic!())
        .unwrap()
        .unwrap();
    assert_eq!((adopted.transitions, adopted.counted), (0, 0));
    assert_eq!(db.meta("uncountable:w").unwrap(), None);
}
#[test]
fn skipped_counts_never_hide_edits_and_recounts_are_quiet() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut pass = Pass::new("w", ObjectFormat::Sha1);
    let first = "const f=()=>0";
    let second = "const f=()=>a||b";
    change(&mut pass, "a.ts", first, 1);
    change(&mut pass, "b.ts", first, 1);
    for path in ["node_modules/lib.ts", "dist/foo.ts", "file.txt"] {
        change(&mut pass, path, first, 1);
    }
    let seed = run(&mut pass, &db, 1, first);
    assert_eq!((seed.files, seed.counted), (2, 1));
    change(&mut pass, "a.ts", second, 2);
    let race = run(&mut pass, &db, 2, "wrong");
    assert_eq!(race.counted, 0);
    let state = db.states("w", "a.ts").unwrap().remove(0);
    assert_eq!(state.counted_at, 1);
    assert_eq!(db.uncounted("w").unwrap().len(), 1);
    let retried = run(&mut pass, &db, 2, second);
    assert_eq!((retried.transitions, retried.edited.len()), (1, 1));
    let raised = Policy {
        threshold: 2,
        ..policy()
    };
    let recount = pass
        .run(&db, &raised, 2, 500, |_| panic!())
        .unwrap()
        .unwrap();
    assert_eq!(
        (recount.mode, recount.counted, recount.transitions),
        ("threshold", 0, 0)
    );
    assert_eq!(db.states("w", "a.ts").unwrap()[0].outcome, Outcome::Pass);
    assert_eq!(
        db.edit("w", &state.check, Measure::Complexity).unwrap(),
        Some((2, 200))
    );
}
#[test]
fn staged_crossings_big_files_and_git_provenance() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut pass = Pass::new("w", ObjectFormat::Sha1);
    pass.part_files = 1;
    let first = "const f=()=>0";
    let second = "const f=()=>a||b";
    change(&mut pass, "a.ts", first, 1);
    change(&mut pass, "b.ts", first, 1);
    run(&mut pass, &db, 1, first);
    change(&mut pass, "a.ts", second, 2);
    pass.committed("a.ts");
    change(&mut pass, "b.ts", second, 2);
    pass.update(
        "big.ts",
        Some(Source {
            blob: "big".into(),
            size: 600_000,
            ignored: false,
        }),
        2,
    );
    let result = run(&mut pass, &db, 3, second);
    assert_eq!(result.transitions, 2);
    assert_eq!(result.edited.len(), 1);
    assert_eq!(result.edited[0].path, "b.ts");
    assert_eq!(db.meta("pulled:w").unwrap().unwrap(), r#"[["a.ts",3]]"#);
    assert_eq!(
        db.meta("tooBigEdits:w").unwrap().unwrap(),
        r#"[["big.ts",2]]"#
    );
    assert!(db.file("w", "big.ts").unwrap().unwrap().too_big);
    assert!(db.uncounted("w").unwrap().is_empty());
    let check = &result.edited[0];
    assert_eq!(db.history("w", check).unwrap().len(), 1);
    assert_eq!(
        db.edit("w", check, Measure::Complexity).unwrap(),
        Some((3, 300))
    );
    assert!(db.history("w recount", check).unwrap().is_empty());
    assert!(db.states("w recount", "b.ts").unwrap().is_empty());
}
#[test]
fn parse_error_is_not_a_recovery_or_a_counter_failure() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut pass = Pass::new("w", ObjectFormat::Sha1);
    for (rev, text) in [
        (1, "function f(){return a||b}"),
        (2, "function f(){return 1"),
        (3, "function f(){return 1}"),
    ] {
        change(&mut pass, "x.ts", text, rev);
        let report = run(&mut pass, &db, rev, text);
        assert_eq!(report.transitions, 0);
        if rev == 2 {
            assert_eq!(db.states("w", "x.ts").unwrap()[0].outcome, Outcome::Unknown);
            assert!(report.retry_at.is_none());
        }
    }
}

#[test]
fn borrowed_pass_replays_staged_edits_head_removals_and_retries() {
    use rusqlite::{Connection, OpenFlags};
    use std::sync::Arc;
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let [db, expected] = dirs
        .each_ref()
        .map(|d| Store::create_scratch(d.path()).unwrap());
    let mut reader =
        Connection::open_with_flags(db.path(), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let [mut p, mut other] = [(); 2].map(|_| Pass::new("w", ObjectFormat::Sha1));
    let policy = policy();
    let first = "const f=()=>0";
    let second = "const f=()=>a||b";
    for (rev, at, text) in [
        (1, 1, first),
        (2, 2, second),
        (3, 3, ""),
        (4, 3, "moved"),
        (4, 4, "bad"),
        (4, 5004, "const f=()=>a&&b"),
    ] {
        for pass in [&mut p, &mut other] {
            pass.part_files = 1;
            if rev <= 2 {
                change(pass, "a.ts", text, rev);
                change(pass, "b.ts", text, rev);
                if rev == 2 {
                    pass.committed("a.ts");
                }
            } else if rev == 3 {
                pass.update("a.ts", None, rev);
                let mut ignored = Source::bytes(second.as_bytes(), ObjectFormat::Sha1);
                ignored.ignored = true;
                pass.update("b.ts", Some(ignored), rev);
            } else if at == 3 {
                change(pass, "retry.ts", "const f=()=>a&&b", rev);
            }
        }
        let read = || {
            if text == "moved" {
                Read::Moved
            } else if text == "bad" {
                Read::Failed("broken".into())
            } else {
                Read::Bytes(text.as_bytes().into())
            }
        };
        let want = other
            .run(&expected, &policy, rev, at, |_| read())
            .unwrap()
            .unwrap();
        let tx = reader.transaction().unwrap();
        let cursor = p.read(&tx).unwrap();
        tx.commit().unwrap();
        let plan = p.plan(cursor, &policy, rev, at).unwrap();
        let tx = reader.transaction().unwrap();
        let inputs = plan.read(&tx).unwrap();
        tx.commit().unwrap();
        let batch = Arc::new(
            inputs
                .compute(
                    |_| {
                        assert!(reader.is_autocommit() && db.connection().is_autocommit());
                        read()
                    },
                    &mut &db,
                )
                .unwrap()
                .unwrap(),
        );
        assert_eq!(batch.report(), &want);
        assert_eq!(batch.needs_refresh(), text == "moved");
        if rev == 2 {
            // Fail after staged states and crossings, before the cursor swap.
            let before = super::store::rows(db.connection());
            db.connection()
                .execute_batch(
                    "CREATE TEMP TRIGGER reject BEFORE UPDATE ON meta
                WHEN NEW.key = 'pass:w' BEGIN SELECT RAISE(ABORT, 'reject'); END;",
                )
                .unwrap();
            let tx = rusqlite::Transaction::new_unchecked(
                db.connection(),
                rusqlite::TransactionBehavior::Immediate,
            )
            .unwrap();
            assert!(batch.apply(&tx).unwrap_err().to_string().contains("reject"));
            tx.rollback().unwrap();
            assert_eq!(super::store::rows(db.connection()), before);
            db.connection()
                .execute_batch("DROP TRIGGER reject")
                .unwrap();
        }
        let job = batch.clone();
        super::store::replay(&db, &expected, move |tx| job.apply(tx));
        if at == 5004 {
            p.update("retry.ts", None, 5);
        }
        p.ack(&batch);
    }
    let next = run(&mut p, &db, 5, "");
    assert_eq!(
        next.removed.len(),
        1,
        "an edit during publication survives ack"
    );
}
