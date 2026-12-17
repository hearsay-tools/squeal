//! Run alone with `cargo test --release -p squeal-code-pass size_l -- --ignored --nocapture`.
use super::store::rows;
use rusqlite::{Result, Transaction, TransactionBehavior};
use squeal_code_pass::{
    crap::{Loader, Step},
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
        .map(|i| hold(db, |tx| stage(tx, i), false))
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

fn cleanup(db: &Store, jobs: usize, clear: impl Fn(&Transaction) -> Result<()>) -> Duration {
    let max = (0..jobs)
        .map(|_| hold(db, &clear, false))
        .max()
        .unwrap_or_default();
    eprintln!("{jobs} cleanups max={max:?}");
    max
}

fn update(p: &mut Pass, rev: i64, text: &str) {
    let source = Source::bytes(text.as_bytes(), ObjectFormat::Sha1);
    for i in 0..2000 {
        for path in [format!("src/{i}.ts"), format!("test/{i}.test.ts")] {
            p.update(&path, Some(source.clone()), rev);
        }
    }
}

#[test]
#[ignore = "writer latency requires an isolated release build"]
fn size_l() {
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let [db, expected] = dirs
        .each_ref()
        .map(|d| Store::create_scratch(d.path()).unwrap());
    let [mut p, mut other] = [(); 2].map(|_| Pass::new("0123456789abcdef", ObjectFormat::Sha1));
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
        Step::new("0123456789abcdef", 0, 0, 1.).run(store).unwrap();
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
            update(pass, rev, &text);
        }
        let read = |_: &str| Read::Bytes(text.as_bytes().into());
        let report = other
            .run(&expected, &policy, rev, rev, read)
            .unwrap()
            .unwrap();
        assert_eq!(report.files, 4000);
        assert_eq!(report.transitions, if rev == 3 { 0 } else { 16000 });
        let cursor = p
            .read(&db.connection().unchecked_transaction().unwrap())
            .unwrap();
        let batch = p
            .plan(cursor, &policy, rev, rev)
            .unwrap()
            .read(&db.connection().unchecked_transaction().unwrap())
            .unwrap()
            .compute(read)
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
        p.ack(&batch);
        if rev != 2 {
            longest = longest.max(cleanup(&db, batch.cleanups(), |tx| batch.cleanup(tx)));
            assert!(rows(db.connection()) == rows(expected.connection()));
        } else {
            // Drop this batch before cleanup. A fresh owner must be able to
            // recount without adopting leftover rows or duplicating history.
            p = Pass::new("0123456789abcdef", ObjectFormat::Sha1);
        }
    }
    let mut step = Step::new("0123456789abcdef", 3, 3, 1.);
    step.exclude = vec!["test/**".into()];
    let files = db.files("0123456789abcdef").unwrap();
    for file in &files {
        step.loaders
            .insert(&file.path, vec![Loader::ready("test.ts", "key")]);
    }
    let plan = step
        .read(&db.connection().unchecked_transaction().unwrap())
        .unwrap()
        .plan()
        .unwrap();
    let batch = plan
        .read(&db.connection().unchecked_transaction().unwrap())
        .unwrap()
        .compute()
        .unwrap();
    assert_eq!(batch.report().judged, 2000);
    assert_eq!(batch.report().transitions, 16000);
    hold(&expected, |tx| batch.apply(tx), false);
    eprintln!("CRAP");
    longest = longest.max(measure(
        &db,
        batch.stages(),
        |tx, i| batch.stage(tx, i),
        |tx| batch.publish(tx),
    ));
    assert!(rows(db.connection()) == rows(expected.connection()));
    assert!(
        longest < Duration::from_millis(200),
        "longest writer hold: {longest:?}"
    );
}
