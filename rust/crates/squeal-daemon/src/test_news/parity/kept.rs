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
fn a_guard_checked_before_the_writer_is_not_read_again_in_it() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    let guard = snapshot(&s, &pin).guard().clone();
    peer_result(&writers);
    writer::snapshot(&s, Main, |tx| {
        cache::FETCHED.take();
        assert!(!guard.unchanged(tx));
        assert!(guard.revalidate(tx)?);
        assert_eq!(cache::FETCHED.take(), 0);
        // Equal results are no proof of the other facts of that read.
        assert!(!guard.unchanged(tx));
        Ok(())
    })
    .unwrap();
    let job = Job::guarded(
        "w",
        Priority::Edit,
        move |tx| {
            cache::DIGESTS.take();
            Ok(Some(guard.revalidate(tx)? && cache::DIGESTS.take() == 0))
        },
        |_| Ok(false),
    );
    let done = (writers.writer(Main).submit(job).unwrap()).wait_until(deadline());
    assert!(matches!(done, Completion::Committed(true)), "{done:?}");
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

fn built(s: &Scratch, pin: &Pin) -> (usize, Read) {
    cache::BUILT.take();
    let read = snapshot(s, pin);
    (cache::BUILT.take(), read)
}

fn write(writers: &Writers, root: &str, sql: &'static str, effect: fn() -> Effect) {
    let job = Job::journal(root, Priority::Edit, move |tx, _| {
        tx.execute_batch(sql)?;
        Ok(((), effect()))
    });
    let done = (writers.writer(Main).submit(job).unwrap()).wait_until(deadline());
    assert!(matches!(done, Completion::Committed(())), "{done:?}");
}

const SEEN: &str = "UPDATE consumers SET last_seen_at=last_seen_at+1";

/// A hook that tells nothing writes only that its session was there (032-577).
#[test]
fn a_contact_leaves_the_finished_read_to_the_next_hook() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    let (first, before) = built(&s, &pin);
    assert_eq!(first, 1);
    for _ in 0..3 {
        write(&writers, "w", SEEN, || Effect::Settlement);
        let (again, after) = built(&s, &pin);
        assert_eq!(again, 0);
        assert!(after.guard().same_digest(before.guard()));
        writer::snapshot(&s, Main, |tx| {
            // It is a read of this snapshot, not of the one before the write.
            assert!(after.guard().unchanged(tx) && !before.guard().unchanged(tx));
            assert!(after.guard().revalidate(tx)?);
            Ok(())
        })
        .unwrap();
    }
}

#[test]
fn every_other_write_ends_the_finished_read() {
    let (_tmp, s, writers, db, pin, peer) = fixture();
    let contact = || write(&writers, "w", SEEN, || Effect::Settlement);
    let own = "UPDATE consumer_views SET told_at=told_at+1 WHERE session_id='a'";
    db.execute_batch("INSERT INTO consumer_views VALUES ('w','a','main',1,'fail',NULL,2)")
        .unwrap();
    let none = Effect::no_result;
    for (what, root, sql, effect) in [
        (
            "a told time",
            "w",
            own,
            (|| Effect::Settlement) as fn() -> Effect,
        ),
        (
            "a told check",
            "w",
            "UPDATE consumer_views SET outcome='pass'",
            || Effect::Settlement,
        ),
        ("a slot", "w", "INSERT INTO meta VALUES ('n','1')", none),
        (
            "a peer's result",
            "peer",
            "UPDATE checks SET first_seen_at=2",
            none,
        ),
        (
            "a peer's edit",
            "peer",
            "UPDATE checks SET first_seen_at=3",
            || Effect::Worktree,
        ),
        (
            "anything",
            "w",
            "UPDATE main.known_states SET outcome='fail'",
            || Effect::Unknown,
        ),
    ] {
        built(&s, &pin);
        contact();
        assert_eq!(built(&s, &pin).0, 0, "{what}");
        write(&writers, root, sql, effect);
        // A contact after it does not bring the old read back.
        contact();
        let (again, read) = built(&s, &pin);
        assert_eq!(again, 1, "{what}");
        writer::snapshot(&s, Main, |tx| {
            let (_, cold) = cache::scan(tx, &pin, None)?;
            assert!(read.guard().same_digest(&cold.guard), "{what}");
            Ok(())
        })
        .unwrap();
    }
    // Another process, another consumer.
    db.execute_batch(SEEN).unwrap();
    assert_eq!(built(&s, &pin).0, 1);
    contact();
    assert_eq!(built(&s, &peer).0, 1);
}

/// Files whose states are counted for a hook that names the worktree `w`.
fn counted(s: &Scratch) -> usize {
    cache::COUNTED.take();
    writer::snapshot(s, Main, |tx| {
        let store = squeal_store::Snapshot::borrowed(tx, Main);
        crate::context::inventory(tx, &store, "w").map(drop)
    })
    .unwrap();
    cache::COUNTED.take()
}

/// Every hook that tells something also says how many test files are current.
#[test]
fn a_saved_result_has_its_own_file_counted_again_and_no_other() {
    let (_tmp, s, writers, db, _, _) = fixture();
    for id in 2..=8 {
        let sql = format!(
            "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
                VALUES ({id},'test','p','{id}.js','case',0,1);
             INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
                VALUES ('w',{id},'pass','stale');"
        );
        db.execute_batch(&sql).unwrap();
    }
    assert_eq!((counted(&s), counted(&s)), (8, 0));
    let result = || Effect::Files {
        dirty: vec![TestFileRef::new("p", "x.js")],
        inventory: None,
    };
    for sql in [
        "UPDATE main.known_states SET outcome='fail' WHERE check_id=1",
        "UPDATE main.known_states SET outcome='pass' WHERE check_id=1",
    ] {
        write(&writers, "w", sql, result);
        assert_eq!(counted(&s), 1, "{sql}");
    }
    write(
        &writers,
        "peer",
        "UPDATE main.known_states SET outcome='pass' WHERE worktree_id='peer'",
        result,
    );
    assert_eq!(counted(&s), 0);
    // An edit of anything may have touched every file.
    write(
        &writers,
        "w",
        "UPDATE main.known_states SET validity='unknown'",
        || Effect::Worktree,
    );
    assert_eq!(counted(&s), 8);
    // Another process, and a new daemon.
    db.execute_batch("UPDATE main.known_states SET validity='stale'")
        .unwrap();
    assert_eq!(counted(&s), 8);
    drop(writers);
    let _writers = Writers::open(&s).unwrap();
    assert_eq!(counted(&s), 8);
}

/// The engine can publish without a write to this store.
#[test]
fn other_engine_evidence_ends_the_finished_read() {
    use crate::registration::evidence::Evidence;
    let (tmp, s, writers, db, pin, _) = fixture();
    db.execute_batch("DELETE FROM main.known_states; DELETE FROM main.test_file_keys")
        .unwrap();
    let policy = Arc::new(squeal_policy::load_bounded_policy(tmp.path()).unwrap());
    let read = |withdrawals| {
        writer::snapshot(&s, Main, |tx| {
            let mut e = Evidence::new("w", "reg", policy.clone(), 0);
            (e.fresh, e.withdrawals) = (true, withdrawals);
            e.growth = Some(crate::inventory::stamp(tx)?);
            cache::BUILT.take();
            cache::live(tx, &pin, 1, &Arc::new(e), true)?;
            Ok(cache::BUILT.take())
        })
        .unwrap()
    };
    let contact = || write(&writers, "w", SEEN, || Effect::Settlement);
    for (withdrawals, builds) in [(0, 1), (0, 0), (1, 1), (1, 0), (0, 1)] {
        contact();
        assert_eq!(read(withdrawals), builds);
    }
    // Nor does it serve a read without an engine.
    contact();
    assert_eq!(built(&s, &pin).0, 1);
}

/// Five agents at work, and room for two images: the hooks of a third neither
/// decode for its next Stop nor end what the others use (032-1245).
#[cfg(feature = "daemon-allocator")]
#[test]
fn a_decode_beside_the_hooks_leaves_the_others_their_room() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    let job = Job::journal("w", Priority::Edit, |_, _| Ok(((), Effect::Verified)));
    let done = (writers.writer(Main).submit(job).unwrap()).wait_until(deadline());
    assert!(matches!(done, Completion::Committed(())), "{done:?}");
    writer::snapshot(&s, Main, |tx| {
        let epoch = writer::epoch(tx).unwrap();
        let images = &epoch.images;
        let has = |wt| images.seed(wt, epoch.commit).is_some();
        let most = cache::Base::sized(tx, &pin, crate::test_news::images::TOGETHER)?;
        images.keep("peer", epoch.commit, &most.into());
        assert!(cache::cold(tx, &pin), "nothing is counted yet");
        cache::decode(tx, pin.key())?;
        assert!(!has("w") && has("peer"));
        assert!(!cache::cold(tx, &pin), "at each tool call");
        // Its Stop needs all results, so there the other image goes.
        read(tx, &pin, 1, None)?;
        assert!(has("w") && !has("peer"));
        // A tool call with nothing to tell keeps it for the next Stop.
        images.older();
        assert!(!cache::cold(tx, &pin));
        assert!(!images.age() && images.warm());
        images.older();
        assert!(images.age() && !images.warm());
        Ok(())
    })
    .unwrap();
}

/// The first decode of a worktree was taken for as large as the largest one
/// here, and put out the image of a smaller one in use (032-1245).
#[cfg(feature = "daemon-allocator")]
#[test]
fn a_decode_beside_the_hooks_counts_first_what_it_will_read() {
    const PEER: usize = 46_000;
    let (_tmp, s, writers, db, pin, _) = fixture();
    // `w` has 54,000 checks, and its consumer was told of one that is gone.
    db.execute_batch(
        "BEGIN;
        WITH RECURSIVE n(i) AS (VALUES(2) UNION ALL SELECT i+1 FROM n WHERE i<=54000)
        INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
            SELECT i,'test','p','x.js','case '||i,0,1 FROM n;
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
            SELECT 'w',id,'pass','stale' FROM checks WHERE id BETWEEN 2 AND 54000;
        INSERT INTO consumer_views VALUES ('w','a','main',54001,'pass',NULL,1);
        COMMIT",
    )
    .unwrap();
    // A save of `w`, then two tool calls: the whole reads that they cost.
    // `ends`: the save ends all images, and the peer's Stop is over before the
    // decode that the first tool call began.
    let save = |ends: bool| {
        write(
            &writers,
            "w",
            "UPDATE main.known_states SET validity='stale' WHERE check_id=1",
            || Effect::Files {
                dirty: vec![TestFileRef::new("p", "x.js")],
                inventory: None,
            },
        );
        writer::snapshot(&s, Main, |tx| {
            let epoch = writer::epoch(tx).unwrap();
            let (images, commit) = (epoch.images.clone(), epoch.commit);
            let peer = Arc::new(cache::Base::sized(tx, &pin, PEER)?);
            if ends {
                for wt in ["w", "peer"] {
                    images.end(&wt.into(), commit);
                }
                let images = images.clone();
                let stop = move || images.keep("peer", commit, &peer);
                cache::DECODING.set(Some(Box::new(stop)));
            } else if images.seed("peer", commit).is_none() {
                images.keep("peer", commit, &peer);
            }
            cache::FETCHED.take();
            for _ in 0..2 {
                if cache::cold(tx, &pin) {
                    cache::decode(tx, pin.key())?;
                }
                assert!(images.seed("peer", commit).is_some(), "it was in use");
            }
            cache::DECODING.take();
            Ok((cache::FETCHED.take(), images.seed("w", commit).is_some()))
        })
        .unwrap()
    };
    // One check too many for both: it is not even begun.
    let saves: Vec<_> = (0..20).map(|_| save(false)).collect();
    assert_eq!(saves, [(0, false); 20]);
    // Begun beside no other, and thrown away at its end: once in a minute.
    let saves: Vec<_> = (0..20).map(|_| save(true).0).collect();
    assert_eq!(saves.iter().sum::<usize>(), 1, "{saves:?}");
    let older = || {
        writer::snapshot(&s, Main, |tx| {
            writer::epoch(tx).unwrap().images.older();
            Ok(())
        })
        .unwrap();
    };
    older();
    assert_eq!(save(true).0, 1);
    // Without the row that is gone both have room.
    db.execute_batch("DELETE FROM consumer_views WHERE check_id=54001")
        .unwrap();
    assert_eq!(save(false), (1, true));
    assert_eq!(save(false), (0, true));
}

/// A Stop always reads, but it puts out no more than it has to.
#[test]
fn the_first_read_of_a_small_worktree_leaves_a_large_one_its_image() {
    let (_tmp, s, _writers, _db, pin, _) = fixture();
    writer::snapshot(&s, Main, |tx| {
        let epoch = writer::epoch(tx).unwrap();
        let most = crate::test_news::images::TOGETHER - 1;
        let large = cache::Base::sized(tx, &pin, most)?;
        epoch.images.keep("peer", epoch.commit, &large.into());
        read(tx, &pin, 1, None)?;
        for wt in ["w", "peer"] {
            assert!(epoch.images.seed(wt, epoch.commit).is_some(), "{wt}");
        }
        Ok(())
    })
    .unwrap();
}
