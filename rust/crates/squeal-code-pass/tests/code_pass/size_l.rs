//! Run alone with `cargo test --release -p squeal-code-pass size_l -- --ignored --nocapture`.
use super::store::rows;
use rusqlite::{Result, Transaction, TransactionBehavior};
use squeal_code_pass::{
    crap::{Memory, Step},
    pass::*,
    store::{COVERAGE_RECORD_VERSION, CoverageRecord, Store},
};
use squeal_keys::files::ObjectFormat;
use std::time::{Duration, Instant};

fn hold(db: &Store, write: impl FnOnce(&Transaction) -> Result<()>, rollback: bool) -> Duration {
    let tx = Transaction::new_unchecked(db.connection(), TransactionBehavior::Immediate).unwrap();
    let start = Instant::now();
    write(&tx).unwrap();
    if rollback {
        tx.rollback().unwrap();
    } else {
        tx.commit().unwrap();
    }
    start.elapsed()
}

fn measure(
    db: &Store,
    stages: usize,
    stage: impl Fn(&Transaction, usize) -> Result<()>,
    publish: impl Fn(&Transaction) -> Result<()>,
) -> Duration {
    let stage_max = (0..stages)
        .map(|i| chunk(db, |tx| stage(tx, i)))
        .max()
        .unwrap_or_default();
    let before = rows(db.connection());
    let rollback = hold(db, &publish, true);
    assert!(rows(db.connection()) == before);
    let commit = hold(db, publish, false);
    eprintln!(
        "{stages} stages max={stage_max:?}, publish rollback={rollback:?}, publish commit={commit:?}"
    );
    stage_max.max(rollback).max(commit)
}

fn chunk(db: &Store, write: impl FnOnce(&Transaction) -> Result<()>) -> Duration {
    let before = db.connection().total_changes();
    let elapsed = hold(db, write, false);
    // Recovery and cleanup remove at most 512 rows from each of three tables.
    assert!(db.connection().total_changes() - before <= 3 * 512);
    elapsed
}

fn cleanup(db: &Store, jobs: usize, clear: impl Fn(&Transaction) -> Result<()>) -> Duration {
    let max = (0..jobs)
        .map(|_| chunk(db, &clear))
        .max()
        .unwrap_or_default();
    eprintln!("{jobs} cleanups max={max:?}");
    max
}

fn update(p: &mut Pass, rev: i64, text: &str, pairs: usize) {
    let source = Source::bytes(text.as_bytes(), ObjectFormat::Sha1);
    for i in 0..pairs {
        for path in [format!("src/{i}.ts"), format!("test/{i}.test.ts")] {
            p.update(&path, Some(source.clone()), rev);
        }
    }
}

#[test]
#[ignore = "writer latency requires an isolated release build"]
fn size_l() {
    let longest = exercise(2000);
    assert!(
        longest < Duration::from_millis(200),
        "longest writer hold: {longest:?}"
    );
}

#[test]
fn replay_and_recover_after_skipping_cleanup() {
    // Exercise multiple chunks in CI too, without a wall-clock assertion.
    exercise(128);
}

const W: &str = "0123456789abcdef";
fn exercise(pairs: usize) -> Duration {
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let [db, expected] = dirs
        .each_ref()
        .map(|d| Store::create_scratch(d.path()).unwrap());
    let [mut p, mut other] = [(); 2].map(|_| Pass::new(W, ObjectFormat::Sha1));
    let mut policy = Policy {
        threshold: 1,
        ..Policy::default()
    };
    // Start empty: initial observations are quiet. Additions in an edit exercise
    // the same empty destination, but also publish 16,000 first-seen failures.
    for (pass, store) in [(&mut p, &db), (&mut other, &expected)] {
        // Match the daemon writer, not the larger standalone scratch cache.
        store
            .connection()
            .execute_batch(
                "PRAGMA cache_size=-2000; PRAGMA temp_store=DEFAULT; PRAGMA foreign_keys=ON",
            )
            .unwrap();
        pass.run(store, &policy, 0, 0, |_| unreachable!()).unwrap();
        Step::new(W, 0, 0, 1.).run(store).unwrap();
        store
            .put_parts(
                "key",
                COVERAGE_RECORD_VERSION,
                &CoverageRecord {
                    sources: vec![],
                    unread: vec![],
                },
                1,
            )
            .unwrap();
    }
    let mut longest = Duration::ZERO;
    for (rev, body) in [(1, "a || b"), (2, "a"), (3, "a")] {
        if rev == 3 {
            policy.threshold = 2;
        }
        let text = (0..4)
            .map(|n| format!("function f{n}(){{return {body}}}\n"))
            .collect::<String>();
        for pass in [&mut p, &mut other] {
            update(pass, rev, &text, pairs);
        }
        let read = |_: &str| Read::Bytes(text.as_bytes().into());
        let report = other
            .run(&expected, &policy, rev, rev, read)
            .unwrap()
            .unwrap();
        assert_eq!(report.files, 2 * pairs);
        assert_eq!(report.transitions, if rev == 3 { 0 } else { 8 * pairs });
        let cursor = p
            .read(&db.connection().unchecked_transaction().unwrap())
            .unwrap();
        let batch = p
            .plan(cursor, &policy, rev, rev)
            .unwrap()
            .read(&db.connection().unchecked_transaction().unwrap())
            .unwrap()
            .compute(read, &mut &db)
            .unwrap()
            .unwrap();
        assert_eq!(batch.report(), &report);
        eprintln!("pass revision {rev}");
        longest = longest.max(measure(
            &db,
            batch.stages(),
            |tx, i| batch.stage(tx, i),
            |tx| batch.publish(tx),
        ));
        assert_eq!(db.files(W).unwrap(), expected.files(W).unwrap());
        assert_eq!(db.files(&format!("{W} recount")).unwrap().len(), 2 * pairs);
        p.ack(&batch);
        if rev != 2 {
            longest = longest.max(cleanup(&db, batch.cleanups(), |tx| batch.cleanup(tx)));
            assert!(rows(db.connection()) == rows(expected.connection()));
        } else {
            // Drop this batch before cleanup. A fresh owner must be able to
            // recount without adopting leftover rows or duplicating history.
            p = Pass::new(W, ObjectFormat::Sha1);
        }
    }
    let mut step = Step::new(W, 3, 3, 1.);
    step.exclude = vec!["test/**".into()];
    let files = db.files(W).unwrap();
    let paths: Vec<_> = files.iter().map(|f| f.path.as_str()).collect();
    super::crap::load(&mut step, &paths, &[("test.ts", "key")]);
    let mut memory = Memory::default();
    let plan = step
        .read(
            &mut memory,
            &db.connection().unchecked_transaction().unwrap(),
        )
        .unwrap()
        .plan(&mut memory);
    let batch = plan
        .read(&db.connection().unchecked_transaction().unwrap())
        .unwrap()
        .compute()
        .unwrap();
    assert_eq!(batch.report().judged, pairs);
    assert_eq!(batch.report().transitions, 8 * pairs);
    assert!(batch.cleanups() > 0);
    hold(&expected, |tx| batch.apply(tx), false);
    eprintln!("CRAP");
    longest = longest.max(measure(
        &db,
        batch.stages(),
        |tx, i| batch.stage(tx, i),
        |tx| batch.publish(tx),
    ));
    longest = longest.max(cleanup(&db, batch.cleanups(), |tx| batch.cleanup(tx)));
    assert!(rows(db.connection()) == rows(expected.connection()));
    longest
}

#[test]
fn first_fill_writes_each_file_only_at_publication() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::create_scratch(dir.path()).unwrap();
    let db = store.connection();
    db.execute_batch(
        "CREATE TEMP TABLE writes (worktree TEXT);
         CREATE TEMP TRIGGER added AFTER INSERT ON files BEGIN
             INSERT INTO writes VALUES(new.worktree_id); END;
         CREATE TEMP TRIGGER changed AFTER UPDATE ON files BEGIN
             INSERT INTO writes VALUES(new.worktree_id); END;",
    )
    .unwrap();
    let mut pass = Pass::new(W, ObjectFormat::Sha1);
    let text = "function a(){} function b(){} function c(){} function d(){}";
    update(&mut pass, 0, text, 128);
    let cursor = pass.read(&db.unchecked_transaction().unwrap()).unwrap();
    let batch = pass
        .plan(cursor, &Policy::default(), 0, 0)
        .unwrap()
        .read(&db.unchecked_transaction().unwrap())
        .unwrap()
        .compute(|_| Read::Bytes(text.as_bytes().into()), &mut &store)
        .unwrap()
        .unwrap();
    assert_eq!(batch.report().mode, "first");
    let writes = || {
        db.query_row(
            "SELECT count(*), count(*) FILTER (WHERE worktree=?1) FROM writes",
            [W],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
        )
        .unwrap()
    };
    for i in 0..batch.stages() {
        chunk(&store, |tx| batch.stage(tx, i));
    }
    assert_eq!(writes(), (0, 0));
    hold(&store, |tx| batch.publish(tx), true);
    assert_eq!(writes(), (0, 0));
    hold(&store, |tx| batch.publish(tx), false);
    cleanup(&store, batch.cleanups(), |tx| batch.cleanup(tx));
    assert_eq!(writes(), (256, 256));
}
