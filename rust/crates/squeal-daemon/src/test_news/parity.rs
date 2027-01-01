//! Compare epoch-backed reads with an untracked connection or a full scan in the same transaction.
mod guarded;
mod known;
mod mark;
mod scale;
mod settlement;
use super::*;
use crate::{
    consumers,
    scratch::Scratch,
    writer::{self, Completion, Job, Priority, Writers},
};
use rusqlite::Connection;
use squeal_hooks::Harness;
use squeal_store::StoreKind::Main;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    time::{Duration, Instant},
};

pub(super) fn fixture() -> (tempfile::TempDir, Scratch, Writers, Connection, Pin, Pin) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let mut db = Connection::open(scratch.database(Main).unwrap()).unwrap();
    let tx = db.transaction().unwrap();
    tx.execute_batch("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES (1,'test','p','x.js','case',0,1);
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity) VALUES ('w',1,'pass','stale');
        INSERT INTO main.test_file_keys VALUES ('w','p','x.js','A',1,NULL);").unwrap();
    let [a, b] = ["a", "b"].map(|session| {
        consumers::open_at_stop(
            &tx,
            &consumers::Key::new("w", session, "main").unwrap(),
            &consumers::Facts::new(1, Harness::OpenCode),
        )
        .unwrap()
        .unwrap()
    });
    tx.commit().unwrap();
    (tmp, scratch, writers, db, a, b)
}

fn snapshot(s: &Scratch, p: &Pin) -> Read {
    writer::snapshot(s, Main, |tx| read(tx, p, 1, None)).unwrap()
}

#[test]
fn reuse_is_tied_to_a_single_unmodified_snapshot() {
    let (_tmp, s, writers, mut db, a, b) = fixture();
    let first = snapshot(&s, &a);
    let roots = news::TempRoots::new(&["/tmp"]);
    let states = |r: &Read| r.snapshot(&roots).states.as_ptr();
    assert_eq!(states(&first), states(&snapshot(&s, &a)));
    let aborted = writer::snapshot(&s, Main, |tx| -> Result<()> {
        assert!(first.guard().unchanged(tx));
        Err(Error::InvalidQuery)
    });
    assert!(aborted.is_err());
    let next = snapshot(&s, &a);
    assert_ne!(states(&first), states(&next));
    let g = next.guard().clone();
    let check = |db: &mut Connection, p: &Pin| {
        let tx = db.transaction().unwrap();
        let full = read(&tx, p, 2, None);
        let expected = g.revalidate(&tx);
        writer::snapshot(&s, Main, |tx| {
            assert_eq!(g.revalidate(tx), expected);
            let new = read(tx, p, 2, None);
            match (new, full) {
                (Ok(new), Ok(old)) => {
                    assert!(new.guard().same_digest(old.guard()));
                    assert_eq!(
                        news::plan(&new.snapshot(&roots), None).patch,
                        news::plan(&old.snapshot(&roots), None).patch
                    );
                }
                (Err(e), Err(f)) => assert_eq!(e, f),
                _ => panic!("scan and cache disagree"),
            }
            Ok(())
        })
        .unwrap();
    };
    check(&mut db, &a);
    check(&mut db, &b);
    let writer = writers.writer(Main);
    let guard = g.clone();
    let job = Job::new("other", Priority::Edit, move |tx| -> Result<()> {
        assert!(guard.revalidate(tx)?);
        tx.execute("UPDATE main.test_file_keys SET key=NULL", [])?;
        assert!(!guard.revalidate(tx)?);
        Err(Error::InvalidQuery)
    });
    assert!(matches!(
        writer
            .submit(job)
            .unwrap()
            .wait_until(Instant::now() + Duration::from_secs(5)),
        Completion::RolledBack { .. }
    ));
    check(&mut db, &a);
    assert_ne!(states(&next), states(&snapshot(&s, &a)));
    for change in [
        "INSERT INTO consumer_views VALUES ('w','a','main',1,'fail',NULL,2)",
        "UPDATE main.test_file_keys SET key='B'",
        "UPDATE main.test_file_keys SET key=NULL",
        "UPDATE main.known_states SET summary=printf('%*s', 8500000, 'x')",
        "UPDATE main.known_states SET summary=NULL",
        "DELETE FROM main.known_states; DELETE FROM main.test_file_keys",
    ] {
        db.execute_batch(change).unwrap();
        check(&mut db, &a);
        check(&mut db, &b);
    }
}

#[test]
fn inherited_checks_share_one_read_of_their_peer() {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static PREPARED: AtomicUsize = AtomicUsize::new(0);
    let (_tmp, _s, _writers, mut db, a, _) = fixture();
    db.execute_batch(
        "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES ('peer','/peer','/git',0,1);
        CREATE TEMP TABLE n AS WITH RECURSIVE n(value) AS
            (VALUES(2) UNION ALL SELECT value+1 FROM n WHERE value<40) SELECT value FROM n;
        INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
            SELECT value,'test','p','x.js','case '||value,0,1 FROM n;
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
            SELECT 'w',value,'pass','stale' FROM n;
        UPDATE main.known_states SET origin_kind='inherited',origin_worktree='peer';",
    )
    .unwrap();
    db.authorizer(Some(|c: AuthContext<'_>| {
        let root = AuthAction::Read {
            table_name: "worktrees",
            column_name: "root",
        };
        PREPARED.fetch_add(usize::from(c.action == root), Relaxed);
        Authorization::Allow
    }))
    .unwrap();
    let tx = db.transaction().unwrap();
    let (_, read) = cache::scan(&tx, &a, None).unwrap();
    assert_eq!(read.states.len(), 40);
    // 40 facts name one peer.
    assert_eq!(PREPARED.load(Relaxed), 1);
}

#[test]
fn old_reader_cannot_repopulate_the_epoch_after_a_peer_commits() {
    let (_tmp, s, writers, mut db, a, _) = fixture();
    let writer = writers.writer(Main);
    writer::snapshot(&s, Main, |old| {
        let job = Job::new("linked", Priority::Edit, |tx| {
            tx.execute("UPDATE main.test_file_keys SET key='peer'", [])
        });
        assert!(matches!(
            writer
                .submit(job)
                .unwrap()
                .wait_until(Instant::now() + Duration::from_secs(5)),
            Completion::Committed(1)
        ));
        let prior = read(old, &a, 1, None)?;
        assert_eq!(prior.history_keys()[0].1.as_deref(), Some("A"));
        let newer = snapshot(&s, &a);
        assert_eq!(newer.history_keys()[0].1.as_deref(), Some("peer"));
        assert!(!newer.guard().revalidate(old)?);
        assert!(prior.guard().revalidate(old)?);
        Ok(())
    })
    .unwrap();
    let read = snapshot(&s, &a);
    let g = read.guard().clone();
    let job = Job::new("linked", Priority::Edit, move |tx| {
        assert!(!g.unchanged(tx));
        let valid = g.revalidate(tx)?;
        tx.execute_batch("SAVEPOINT s; UPDATE main.test_file_keys SET key=NULL;")?;
        let changed = g.revalidate(tx)?;
        tx.execute_batch("ROLLBACK TO s; RELEASE s;")?;
        Ok((valid, changed, g.unchanged(tx), g.revalidate(tx)?))
    });
    assert!(matches!(
        writer
            .submit(job)
            .unwrap()
            .wait_until(Instant::now() + Duration::from_secs(5)),
        Completion::Committed((true, false, false, true))
    ));
    let current = snapshot(&s, &a);
    db.execute("UPDATE main.test_file_keys SET key=NULL", [])
        .unwrap();
    let full = db.transaction().unwrap();
    assert!(!current.guard().revalidate(&full).unwrap());
    writer::snapshot(&s, Main, |tx| {
        assert!(!current.guard().unchanged(tx));
        assert!(!current.guard().revalidate(tx)?);
        Ok(())
    })
    .unwrap();
}

#[test]
fn uncounted_schema_change_cannot_reuse_guard() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    let g = snapshot(&s, &pin).guard().clone();
    // Fault injection, not a supported writer operation. SQLite does not
    // count a shadow table in total_changes, but it changes the SQL lookup.
    let job = Job::new("linked", Priority::Edit, move |tx| {
        let before = tx.total_changes();
        tx.execute_batch(
            "DROP VIEW temp.test_file_keys;
             CREATE TEMP TABLE test_file_keys AS SELECT * FROM main.test_file_keys WHERE 0;",
        )?;
        let ok = tx.total_changes() == before && !g.unchanged(tx) && !g.revalidate(tx)?;
        tx.execute_batch("DROP TABLE temp.test_file_keys")?;
        Ok(ok)
    });
    let reply = writers
        .writer(Main)
        .submit(job)
        .unwrap()
        .wait_until(Instant::now() + Duration::from_secs(5));
    assert!(matches!(reply, Completion::Committed(true)), "{reply:?}");
    // Dropping the shadow does not restore trust in the handle.
    touch_after_schema_change(&s, &writers, &pin, "A");
}

#[test]
fn review_temp_schema_uncertain() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    let job = Job::new("w", Priority::Edit, |tx| {
        tx.execute_batch(
            "DROP VIEW temp.test_file_keys;
             CREATE TEMP TRIGGER changed AFTER UPDATE ON main.consumers
             BEGIN UPDATE test_file_keys SET key='changed'; END;",
        )
    });
    let reply = writers
        .writer(Main)
        .submit(job)
        .unwrap()
        .wait_until(Instant::now() + Duration::from_secs(5));
    assert!(matches!(reply, Completion::Committed(())), "{reply:?}");
    touch_after_schema_change(&s, &writers, &pin, "changed");

    // A narrow Results-style effect must not seed a successor either.
    let job = Job::journal("w", Priority::Edit, |_, verified| {
        assert!(!verified);
        Ok((
            (),
            writer::Effect::Files {
                dirty: vec![TestFileRef::new("p", "other.js")],
                inventory: None,
            },
        ))
    });
    let reply = writers
        .writer(Main)
        .submit(job)
        .unwrap()
        .wait_until(Instant::now() + Duration::from_secs(5));
    assert!(matches!(reply, Completion::Committed(())), "{reply:?}");
    writer::snapshot(&s, Main, |tx| {
        let warm = read(tx, &pin, 5, None)?;
        assert_eq!(warm.guard().digest, proof::digest(tx, &pin, None, false)?);
        assert_eq!(writer::epoch(tx).unwrap().refetched(), 1);
        Ok(())
    })
    .unwrap();
}

fn touch_after_schema_change(s: &Scratch, writers: &Writers, pin: &Pin, expected: &str) {
    let prior = snapshot(s, pin);
    let guard = prior.guard().clone();
    let owner = pin.clone();
    let job = Job::guarded(
        "w",
        Priority::Edit,
        move |tx| {
            assert!(!guard.unchanged(tx));
            assert!(guard.revalidate(tx)?);
            Ok(None)
        },
        move |tx| owner.touch(tx, 4, false),
    )
    .settlement();
    let reply = writers
        .writer(Main)
        .submit(job)
        .unwrap()
        .wait_until(Instant::now() + Duration::from_secs(5));
    assert!(matches!(reply, Completion::Committed(true)), "{reply:?}");
    writer::snapshot(s, Main, |tx| {
        let warm = read(tx, pin, 4, None)?;
        let (_, cold) = cache::scan(tx, pin, None)?;
        assert_eq!(cold.history_keys[0].1.as_deref(), Some(expected));
        assert_eq!(warm.history_keys(), cold.history_keys);
        assert_eq!(warm.guard().digest, proof::digest(tx, pin, None, false)?);
        assert!(warm.guard().same_digest(&cold.guard));
        assert_eq!(writer::epoch(tx).unwrap().refetched(), 1);
        Ok(())
    })
    .unwrap();
}

#[test]
fn open_returning_cursor_cannot_reuse_a_pre_write_snapshot() {
    for guarded in [false, true] {
        check_returning(guarded);
    }
}

fn check_returning(guarded: bool) {
    let (_tmp, s, writers, mut db, pin, _) = fixture();
    let cached = snapshot(&s, &pin);
    let control = read(&db.transaction().unwrap(), &pin, 1, None).unwrap();
    assert!(cached.guard().same_digest(control.guard()));
    assert!(cached.rows.view.is_empty());
    let g = cached.guard().clone();
    let apply = move |tx: &Transaction<'_>| {
        assert!(writer::epoch(tx).is_none());
        let before = tx.total_changes();
        let mut insert = tx.prepare(
            "INSERT INTO consumer_views VALUES ('w','a','main',1,'fail',NULL,2) RETURNING check_id",
        )?;
        let mut rows = insert.query([])?;
        assert_eq!(rows.next()?.unwrap().get::<_, i64>(0)?, 1);
        assert_eq!(tx.total_changes(), before);
        let check = || -> Result<()> {
            let projected = read(tx, &pin, 2, None)?;
            let (_, full) = cache::scan(tx, &pin, None)?;
            assert_eq!(full.view.len(), 1);
            assert_eq!(projected.rows.view, full.view);
            assert!(projected.guard().same_digest(&full.guard));
            let expected = control.guard().revalidate(tx)?;
            assert!(!expected);
            assert_eq!(cached.guard().revalidate(tx)?, expected);
            Ok(())
        };
        check()?;
        assert!(rows.next()?.is_none());
        check()
    };
    let job = if guarded {
        Job::guarded(
            "w",
            Priority::Edit,
            move |tx| {
                assert!(g.unchanged(tx) && g.revalidate(tx)?);
                Ok(None)
            },
            apply,
        )
    } else {
        Job::new("w", Priority::Edit, apply)
    };
    let reply = writers
        .writer(Main)
        .submit(job)
        .unwrap()
        .wait_until(Instant::now() + Duration::from_secs(5));
    assert!(matches!(reply, Completion::Committed(())), "{reply:?}");
}

#[test]
fn verified_inventory_lineage_stops_at_arbitrary_external_and_rollback() {
    use writer::Effect;
    let (_tmp, _s, writers, db, _, _) = fixture();
    let writer = writers.writer(Main);
    let run = |job| {
        writer
            .submit(job)
            .unwrap()
            .wait_until(Instant::now() + Duration::from_secs(5))
    };
    let inventory = |want| {
        let job = Job::journal("w", Priority::Reconcile, move |_, verified| {
            Ok((verified, Effect::Verified))
        });
        assert!(matches!(run(job),Completion::Committed(got) if got==want));
    };
    inventory(false);
    inventory(true);
    db.execute("UPDATE main.known_states SET summary='tampered'", [])
        .unwrap();
    inventory(false);
    assert!(matches!(
        run(Job::new("w", Priority::Edit, |tx| {
            tx.execute("UPDATE main.test_file_keys SET key=NULL", [])?;
            Ok(true)
        })),
        Completion::Committed(true)
    ));
    inventory(false);
    assert!(matches!(
        run(Job::journal("w", Priority::Edit, |_, _| Err(
            Error::InvalidQuery
        ))),
        Completion::RolledBack { .. }
    ));
    inventory(false);
    inventory(true);
}

/// The writer cleans up when nobody writes. That is no write: the next edit may
/// still trust the rows that it does not touch (032-616).
#[test]
fn verified_inventory_lineage_outlives_a_rest_but_no_foreign_write() {
    use writer::Effect;
    let (_tmp, _s, writers, db, _, _) = fixture();
    let writer = writers.writer(Main);
    let inventory = || {
        let job = Job::journal("w", Priority::Reconcile, move |_, verified| {
            Ok((verified, Effect::Verified))
        });
        let end = Instant::now() + Duration::from_secs(5);
        match writer.submit(job).unwrap().wait_until(end) {
            Completion::Committed(verified) => verified,
            other => panic!("{other:?}"),
        }
    };
    let rests = || {
        let before = writer.stats().shrinks;
        let end = Instant::now() + Duration::from_secs(30);
        crate::poll::until(end, 20, || writer.stats().shrinks > before);
        assert!(writer.stats().shrinks > before, "no rest");
    };
    let foreign = |summary: &str| {
        let sql = "UPDATE main.known_states SET summary=?";
        assert_eq!(db.execute(sql, [summary]).unwrap(), 1);
    };
    assert!(!inventory());
    rests();
    assert!(inventory(), "a rest");
    // Before the clean-up, and after it.
    foreign("tampered");
    rests();
    assert!(!inventory(), "a foreign write, then a rest");
    rests();
    foreign("again");
    assert!(!inventory(), "a rest, then a foreign write");
    rests();
    assert!(inventory());
    // A copy in the place of the store, as `cp -p` leaves it: the same file, size
    // and time. SQLite does not see it.
    rests();
    let store = std::path::PathBuf::from(db.path().unwrap());
    let copy = store.with_extension("copy");
    std::fs::copy(&store, &copy).unwrap();
    let before = std::fs::metadata(&store).unwrap();
    let other = rusqlite::Connection::open(&copy).unwrap();
    let sql = "UPDATE main.known_states SET summary='restored'; PRAGMA wal_checkpoint(TRUNCATE);";
    other.execute_batch(sql).unwrap();
    drop(other);
    std::fs::write(&store, std::fs::read(&copy).unwrap()).unwrap();
    let file = std::fs::File::options().write(true).open(&store).unwrap();
    file.set_modified(before.modified().unwrap()).unwrap();
    let after = std::fs::metadata(&store).unwrap();
    assert_eq!(after.len(), before.len());
    assert_eq!(after.modified().unwrap(), before.modified().unwrap());
    assert!(!inventory(), "a restored copy");
}

/// An agent's tool calls are seconds apart. Without this the hook of each one
/// decoded all 46,000 checks of a large worktree anew (032-549).
#[test]
fn a_kept_read_outlives_seconds_without_a_job() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    let writer = writers.writer(Main);
    let job = Job::journal("w", Priority::Edit, |_, _| {
        Ok(((), writer::Effect::Settlement))
    });
    let end = Instant::now() + Duration::from_secs(5);
    let done = writer.submit(job).unwrap().wait_until(end);
    assert!(matches!(done, Completion::Committed(())));
    let first = snapshot(&s, &pin);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(writer.stats().shrinks, 0);
    assert!(std::sync::Arc::ptr_eq(
        &first.rows,
        &snapshot(&s, &pin).rows
    ));
}

/// The daemon's own small jobs come so often that the writer never cleans up:
/// 70 MB stayed for each worktree in which an agent had once worked (032-1245).
#[test]
fn a_read_that_no_hook_used_for_a_minute_goes_with_any_commit() {
    use writer::Effect;
    let effects: [fn() -> Effect; 4] = [
        || Effect::Unchanged,
        || Effect::Settlement,
        Effect::no_result,
        || Effect::Files {
            dirty: vec![TestFileRef::new("p", "x.js")],
            inventory: None,
        },
    ];
    for effect in effects {
        let (_tmp, s, writers, _db, pin, _) = fixture();
        let commit = |effect: fn() -> Effect| {
            let job = Job::journal("w", Priority::Edit, move |_, trusted| {
                Ok((trusted, effect()))
            });
            let ticket = writers.writer(Main).submit(job).unwrap();
            match ticket.wait_until(Instant::now() + Duration::from_secs(5)) {
                Completion::Committed(trusted) => trusted,
                other => panic!("{other:?}"),
            }
        };
        let images =
            || writer::snapshot(&s, Main, |tx| Ok(writer::epoch(tx).unwrap().images.clone()));
        commit(|| Effect::Verified);
        let rows = std::sync::Arc::downgrade(&snapshot(&s, &pin).rows);
        assert!(commit(effect));
        assert!(images().unwrap().warm());
        images().unwrap().older();
        assert!(commit(effect));
        assert!(!images().unwrap().warm());
        assert!(rows.upgrade().is_none(), "somebody else keeps it");
        // That was no write: an edit still withdraws its own tests alone.
        assert!(commit(effect), "the trust in the rows");
        assert_eq!(snapshot(&s, &pin).rows.states.len(), 1);
    }
}

#[test]
fn patching_replays_identical_digest_including_revision_and_told_only_rows() {
    use writer::Effect;
    let (_tmp, s, writers, db, pin, _) = fixture();
    db.execute_batch("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES (2,'file','p','a.js','',0,1),(3,'test','p','x.js','gone',0,1);
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity) VALUES ('w',2,'pass','stale');
        INSERT INTO main.test_file_keys VALUES ('w','p','a.js','A',1,NULL);").unwrap();
    let writer = writers.writer(Main);
    let mut previous = snapshot(&s, &pin);
    for (sql, dirty, revision) in [
        (
            "INSERT INTO consumer_views VALUES ('w','a','main',3,'fail',NULL,2)",
            false,
            None,
        ),
        (
            "UPDATE main.test_file_keys SET key=NULL WHERE path='x.js'",
            true,
            None,
        ),
        (
            "UPDATE main.test_file_keys SET revision=2; UPDATE main.test_file_keys SET key='new' WHERE path='x.js'",
            true,
            Some(2),
        ),
        (
            "UPDATE main.known_states SET summary='changed',outcome='fail' WHERE check_id=1",
            true,
            None,
        ),
        ("DELETE FROM consumer_views", false, None),
    ] {
        let job = Job::journal("w", Priority::Edit, move |tx, _| {
            tx.execute_batch(sql)?;
            Ok((
                (),
                if dirty {
                    Effect::Files {
                        dirty: vec![TestFileRef::new("p", "x.js")],
                        inventory: revision,
                    }
                } else {
                    Effect::Settlement
                },
            ))
        });
        assert!(matches!(
            writer
                .submit(job)
                .unwrap()
                .wait_until(Instant::now() + Duration::from_secs(5)),
            Completion::Committed(())
        ));
        previous = writer::snapshot(&s, Main, |tx| {
            let warm = read(tx, &pin, 2, None)?;
            let (_, cold) = cache::scan(tx, &pin, None)?;
            assert_eq!(warm.guard().digest, proof::digest(tx, &pin, None, false)?);
            assert!(warm.guard().same_digest(&cold.guard));
            assert_eq!(
                previous.guard().revalidate(tx)?,
                previous.guard().same_digest(&cold.guard)
            );
            assert_eq!(warm.rows.view, cold.view);
            assert_eq!(
                crate::writer::epoch(tx).unwrap().refetched(),
                usize::from(dirty)
            );
            Ok(warm)
        })
        .unwrap();
    }
}

mod images;
mod installs;
mod kept;
mod opening;
mod witnesses;
