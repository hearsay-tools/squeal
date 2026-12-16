use super::*;

#[test]
fn shutdown_includes_final_drained_counters() {
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let reply = d.call("shutdown", &[]);
    assert_eq!(reply["drained"].as_bool(), Some(true));
    for name in ["main", "code", "lint"] {
        let stats = &reply["writers"][name];
        assert_eq!(stats["closed"].as_bool(), Some(true));
        assert_eq!(stats["depth"], 0);
        assert_eq!(stats["committedChanges"], 0);
        assert_eq!(stats["holdsOver250ms"], 0);
    }
    wait(|| !d.scratch.socket().unwrap().exists());
}

#[test]
fn holds_distinguish_rollback_and_queue_wait_from_busy_begin() {
    use squeal_daemon::{
        scratch::Scratch,
        writer::{Completion, Job, Priority, Writers},
    };
    use squeal_store::StoreKind;
    use std::time::{Duration, Instant};
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let w = writers.writer(StoreKind::Main);
    let end = Instant::now() + Duration::from_secs(5);
    let other = rusqlite::Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let job = || Job::new("root", Priority::Edit, |_| Ok(()));
    assert!(matches!(
        w.submit(job()).unwrap().wait_until(end),
        Completion::RolledBack { .. }
    ));
    other.execute_batch("ROLLBACK").unwrap();
    let ticket = w
        .submit(Job::new("root", Priority::Edit, |tx| {
            tx.execute_batch("CREATE TEMP TABLE probe(x); INSERT INTO probe VALUES(1)")?;
            std::thread::sleep(Duration::from_millis(270));
            Err::<(), _>(rusqlite::Error::InvalidQuery)
        }))
        .unwrap();
    let fence = w.fence("root").unwrap();
    assert!(matches!(
        ticket.wait_until(end),
        Completion::RolledBack { .. }
    ));
    assert!(matches!(fence.wait_until(end), Completion::Committed(())));
    assert_eq!(w.stats().committed_changes, 0);
    assert!(matches!(
        w.submit(Job::new("root", Priority::Edit, |tx| tx.execute_batch(
            "CREATE TEMP TABLE probe(x); INSERT INTO probe VALUES(1),(2)"
        )))
        .unwrap()
        .wait_until(end),
        Completion::Committed(())
    ));
    writers.close().unwrap();
    let s = w.stats();
    assert_eq!(s.committed_changes, 2);
    assert!(s.busy_attempts > 0 && !s.busy.is_zero());
    assert!(s.wait > Duration::from_millis(250));
    assert_eq!(s.holds_over_250ms, 1);
    assert!(s.recent_holds[0].rollback);
    assert_eq!(s.max_hold, s.recent_holds[0].duration);
}
