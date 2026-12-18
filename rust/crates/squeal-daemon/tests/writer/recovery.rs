use super::*;
use std::{sync::Barrier, thread};

#[test]
fn two_readers_after_writer_rollback() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let kind = StoreKind::Main;
    let writer = writers.writer(kind);
    for _ in 0..1000 {
        let job = Job::<()>::new("root", Priority::Ledger, |tx| {
            tx.execute("INSERT INTO meta VALUES('partial','1')", [])?;
            Err(rusqlite::Error::InvalidQuery)
        });
        let Completion::RolledBack { error, .. } = wait(writer.submit(job).unwrap()) else {
            panic!("expected a known rollback");
        };
        assert!(matches!(
            error
                .get_ref()
                .and_then(|e| e.downcast_ref::<rusqlite::Error>()),
            Some(rusqlite::Error::InvalidQuery)
        ));
        // Both readers race to rebuild the WAL index after the writer closed.
        let start = Barrier::new(2);
        let read = || {
            let mut calls = 0;
            start.wait();
            let value = squeal_daemon::writer::snapshot_until(
                &scratch,
                kind,
                Instant::now() + Duration::from_secs(5),
                |tx| {
                    calls += 1;
                    count(tx)
                },
            );
            (value, calls)
        };
        let pair = thread::scope(|scope| {
            let peer = scope.spawn(read);
            [read(), peer.join().unwrap()]
        });
        for (result, calls) in pair {
            assert_eq!((result.unwrap(), calls), (0, 1));
        }
    }
    writers.close().unwrap();
}
