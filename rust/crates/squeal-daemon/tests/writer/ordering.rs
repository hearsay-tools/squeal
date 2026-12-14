use super::*;
use squeal_daemon::writer::{CAPACITY, Rejected, Writer};
use std::sync::{Arc, Barrier, mpsc};
use std::thread;

// Test-only, bounded delay to hold one writer at a known point. Never part
// of an engine job. Dropping the sender also releases a failed test.
fn stall(writer: &Writer) -> mpsc::Sender<()> {
    let (started, ready) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let job = Job::new("A", Priority::Ledger, move |tx| {
        tx.execute("INSERT INTO meta VALUES('initial','0')", [])?;
        started.send(()).unwrap();
        gate.recv_timeout(Duration::from_secs(5)).unwrap();
        Ok(())
    });
    let ticket = writer.submit(job).unwrap();
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    // Timing out drops the ticket, but must not cancel the accepted write.
    assert!(
        matches!(ticket.wait_until(Instant::now()), Completion::Ambiguous(e)
        if e.kind() == std::io::ErrorKind::TimedOut)
    );
    release
}

#[test]
fn priority_only_among_root_heads_fence_cannot_overtake() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    for kind in StoreKind::ALL {
        let writer = writers.writer(kind);
        let release = stall(&writer);
        assert_eq!(snapshot(&scratch, kind, |tx| count(tx)).unwrap(), 0);
        let mut tickets = vec![];
        for (root, priority, key) in [
            ("A", Priority::Reconcile, "A1"),
            ("A", Priority::Edit, "A2"),
            ("D", Priority::Prune, "D1"),
            ("B", Priority::Ledger, "B1"),
            ("C", Priority::Edit, "C1"),
            ("B", Priority::Edit, "B2"),
            ("E", Priority::Ledger, "E1"),
        ] {
            tickets.push(writer.submit(insert(root, priority, key)).unwrap());
        }
        let mut fence = writer.fence("A").unwrap();
        assert!(fence.poll().is_none());
        assert!(tickets[0].poll().is_none());
        for other in StoreKind::ALL.into_iter().filter(|other| *other != kind) {
            committed(
                writers
                    .writer(other)
                    .submit(Job::new("A", Priority::Edit, |tx| count(tx)))
                    .unwrap(),
            );
        }
        release.send(()).unwrap();
        committed(fence);
        assert!(matches!(
            tickets.remove(1).wait_until(Instant::now()),
            Completion::Committed(1)
        ));
        committed(tickets.pop().unwrap());
        committed(writer.fence("D").unwrap());
        let keys = snapshot(&scratch, kind, |tx| {
            tx.prepare("SELECT key FROM meta ORDER BY rowid")?
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .unwrap();
        assert_eq!(keys, ["initial", "C1", "B1", "B2", "E1", "A1", "A2", "D1"]);
        assert_eq!(writer.stats().busy, Duration::ZERO);
        assert!(writer.stats().wait > Duration::ZERO);
    }
    writers.close().unwrap();
}

#[test]
fn concurrent_producers_fill_independent_queues_close_drains_and_rejects_late_submit() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let mut held = vec![];
    for kind in StoreKind::ALL {
        let writer = writers.writer(kind);
        let release = stall(&writer);
        let start = Arc::new(Barrier::new(4));
        let producers: Vec<_> = (0..4)
            .map(|id| {
                let start = start.clone();
                let writer = writer.clone();
                thread::spawn(move || {
                    start.wait();
                    (0..CAPACITY / 4)
                        .map(|n| {
                            let key = format!("{id}-{n}");
                            let priority = if n % 2 == 0 {
                                Priority::Reconcile
                            } else {
                                Priority::Edit
                            };
                            writer
                                .submit(Job::new(format!("p{id}"), priority, move |tx| {
                                    tx.execute("INSERT INTO meta VALUES(?, '1')", [&key])?;
                                    Ok(tx.last_insert_rowid())
                                }))
                                .unwrap()
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let replies: Vec<_> = producers.into_iter().map(|p| p.join().unwrap()).collect();
        let Rejected::Full(rejected) = writer
            .submit(insert("Z", Priority::Edit, "full"))
            .unwrap_err()
        else {
            panic!()
        };
        assert!(matches!(writer.fence("Z"), Err(Rejected::Full(()))));
        assert_eq!(writer.stats().depth, CAPACITY);
        held.push((writer, release, replies, rejected));
    }
    for (_, release, ..) in &held {
        release.send(()).unwrap();
    }
    writers.close().unwrap();
    for (writer, _, replies, rejected) in held {
        for producer in replies {
            let ids: Vec<_> = producer.into_iter().map(committed).collect();
            assert!(ids.windows(2).all(|p| p[0] < p[1]));
        }
        assert!(matches!(writer.submit(rejected), Err(Rejected::Closed(_))));
        let stats = writer.stats();
        assert_eq!(stats.peak_depth, CAPACITY);
        assert_eq!(stats.full, 2);
        assert_eq!(stats.commits as usize, CAPACITY + 1);
        assert_eq!(stats.depth, 0);
        assert!(stats.closed && !stats.active);
    }
}

#[test]
fn fence_drains_earlier_clone_work_not_a_later_retry() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let writer = writers.writer(StoreKind::Main);
    let clone = writer.clone();
    let (release_late, gate) = mpsc::channel();
    let retry = Job::new("A", Priority::Edit, move |tx| {
        tx.query_row("SELECT key FROM meta WHERE key='earlier'", [], |_| Ok(()))?;
        gate.recv_timeout(Duration::from_secs(5)).unwrap();
        Ok(())
    });
    let Completion::RolledBack { job, .. } = wait(clone.submit(retry).unwrap()) else {
        panic!()
    };
    let release = stall(&writer);
    let mut before = clone
        .submit(insert("A", Priority::Prune, "earlier"))
        .unwrap();
    let fence = writers.writer(StoreKind::Main).fence("A").unwrap();
    // Deliberately submit after the fence. This is why retirement must stop
    // retries too. The fence does not cover this job, even on the same root.
    let mut after = clone.submit(job).unwrap();
    release.send(()).unwrap();
    committed(fence);
    assert!(matches!(before.poll(), Some(Completion::Committed(1))));
    assert!(after.poll().is_none());
    release_late.send(()).unwrap();
    committed(after);
    writers.close().unwrap();
}
