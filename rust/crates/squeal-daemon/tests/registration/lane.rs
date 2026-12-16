#[path = "../common/repo.rs"]
mod seed;
use super::*;
use crate::writer::Writers;
use squeal_scheduler::capacity::Capacity;

#[test]
fn superseded_analysis_rolls_back_without_failing_or_reopening_the_writer() {
    let tmp = seed::repo();
    let scratch = Scratch::initialize(&tmp.path().join("repo").canonicalize().unwrap()).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    for kind in [StoreKind::Code, StoreKind::Lint] {
        let db = Backend {
            pids: Default::default(),
            kind,
            scratch: scratch.clone(),
            capacity: Capacity::new(1.try_into().unwrap(), 1.try_into().unwrap()),
            origin: std::time::Instant::now(),
            id: "root".into(),
            writer: writers.writer(kind),
            shared: Default::default(),
            active: Default::default(),
            broken: Default::default(),
        };
        db.write(|tx| tx.execute_batch("CREATE TEMP TABLE probe(x)"))
            .unwrap();
        let shared = db.shared.clone();
        let err = db
            .write(move |tx| {
                tx.execute_batch("INSERT INTO probe VALUES(1),(2)")?;
                shared.generation.fetch_add(1, Ordering::AcqRel);
                Ok(())
            })
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        let stats = db.writer.stats();
        assert_eq!(
            (stats.commits, stats.committed_changes, stats.failures),
            (1, 0, 0)
        );
        db.active.store(1, Ordering::Release);
        db.write(|tx| {
            let rows: i64 = tx.query_row("SELECT count(*) FROM probe", [], |r| r.get(0))?;
            assert_eq!(rows, 0); // TEMP still exists on the same connection.
            Ok(())
        })
        .unwrap();
        assert!(
            db.write(|tx| tx.execute_batch("INSERT INTO missing VALUES(1)"))
                .is_err()
        );
        assert_eq!(db.writer.stats().failures, 1);
        assert!(db.broken.load(Ordering::Acquire));
    }
    writers.close().unwrap();
}
