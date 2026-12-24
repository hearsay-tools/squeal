//! What a kept image saves, and what ends it.
use super::*;
use crate::writer::Effect;

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

/// A run in another worktree saves the results of one file.
fn peer_result(writers: &Writers) {
    let job = Job::journal("peer", Priority::Edit, |tx, _| {
        tx.execute(
            "INSERT INTO meta VALUES ('n','1') ON CONFLICT DO UPDATE SET value=value+1",
            [],
        )?;
        let dirty = vec![TestFileRef::new("p", "x.js")];
        let inventory = None;
        Ok(((), Effect::Files { dirty, inventory }))
    });
    let done = (writers.writer(Main).submit(job).unwrap()).wait_until(deadline());
    assert!(matches!(done, Completion::Committed(())), "{done:?}");
}

fn fetched(s: &Scratch, pin: &Pin) -> usize {
    cache::FETCHED.take();
    snapshot(s, pin);
    cache::FETCHED.take()
}

#[test]
fn a_reader_during_a_commit_does_not_take_it_for_another_process() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    assert_eq!(fetched(&s, &pin), 1);
    let ended = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !ended.load(std::sync::atomic::Ordering::Relaxed) {
                writer::snapshot(&s, Main, |_| Ok(())).unwrap();
            }
        });
        for _ in 0..300 {
            peer_result(&writers);
        }
        ended.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    assert_eq!(fetched(&s, &pin), 0);
}

#[test]
fn a_new_daemon_starts_without_an_image() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    assert_eq!((fetched(&s, &pin), fetched(&s, &pin)), (1, 0));
    drop(writers);
    let _writers = Writers::open(&s).unwrap();
    assert_eq!(fetched(&s, &pin), 1);
}

#[test]
fn a_read_that_the_engine_overtook_leaves_the_image() {
    let (_tmp, s, _writers, _db, pin, _) = fixture();
    assert_eq!(fetched(&s, &pin), 1);
    let refused = writer::snapshot(&s, Main, |tx| -> Result<()> {
        read(tx, &pin, 1, None)?;
        Err(crate::hook_read::Moved::sql("published"))
    });
    assert!(refused.is_err());
    assert_eq!(fetched(&s, &pin), 0);
}
