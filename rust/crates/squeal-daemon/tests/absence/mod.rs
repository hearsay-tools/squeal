//! Missing-main evidence is a comparison, never a consumer pin.
mod fixture;
use fixture::{Owner, facts, fixture, git};
use rusqlite::{Result, Transaction};
use squeal_daemon::{
    consumers::{self, Key},
    scratch::Scratch,
    writer::{Completion, snapshot},
};
use squeal_store::{StoreKind::Main, layout};

#[test]
fn first_open_and_end_between_snapshots_invalidates_absence_after_reopen() {
    if crate::isolate_handoff() {
        return;
    }
    let dir = fixture();
    let before = Owner::open(dir.path());
    let prior = before.absence();
    drop(before);
    let middle = Owner::open(dir.path());
    assert!(middle.current(&prior));
    let pin = middle.write(|tx, key| Ok(consumers::open_at_stop(tx, key, &facts())?.unwrap()));
    assert!(middle.write(move |tx, _| pin.end(tx, 1)));
    let next = middle.absence();
    drop(middle);
    let after = Owner::open(dir.path());
    assert!(!after.current(&prior));
    assert!(after.current(&next));
    // Even identical departure timestamps cannot restore the populated fence.
    let pin = after.write(|tx, key| Ok(consumers::open_at_stop(tx, key, &facts())?.unwrap()));
    assert!(after.write(move |tx, _| pin.end(tx, 1)));
    assert!(!after.current(&next));
}

#[test]
fn no_observation_from_uninitialized_store_and_no_initialization_on_read() {
    let dir = fixture();
    let root = dir.path().canonicalize().unwrap();
    let scratch = Scratch::open(&root).unwrap();
    let id = layout::worktree_id_of_real_path(root.to_str().unwrap());
    let key = Key::new(&id, "session", "main").unwrap();
    assert!(snapshot(&scratch, Main, |tx| key.absence(tx)).is_err());
    assert!(!consumers::has_store(&scratch).unwrap());

    let owner = Owner::open(&root);
    let prior = owner.absence();
    assert!(owner.current(&prior));
    snapshot(&scratch, Main, |tx| {
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM meta WHERE key LIKE 'dev.consumer-%'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(count, 0);
        assert!(!prior.current(tx, &Key::new(&id, "other", "main")?)?);
        assert!(!prior.current(tx, &Key::new(&id, "session", "child")?)?);
        Ok(())
    })
    .unwrap();
}

#[test]
fn registration_and_fence_roll_back_together_then_only_one_first_stop_can_win() {
    let dir = fixture();
    let owner = Owner::open(dir.path());
    let prior = owner.absence();
    let result = owner.submit(|tx, key| {
        let pin = consumers::open_at_stop(tx, key, &facts())?.unwrap();
        assert_eq!(fence(tx, key)?, format!("\"{}\"", pin.generation().0));
        Err::<(), _>(rusqlite::Error::InvalidQuery)
    });
    assert!(matches!(result, Completion::RolledBack { .. }));
    assert!(owner.current(&prior));
    let admit = move |tx: &Transaction<'_>, key: &Key| {
        if !prior.current(tx, key)? {
            return Ok(false);
        }
        Ok(consumers::open_at_stop(tx, key, &facts())?.is_some())
    };
    assert!(owner.write(admit.clone()));
    assert!(
        snapshot(&owner.scratch, Main, |tx| owner.key.absence(tx))
            .unwrap()
            .is_none()
    );
    assert!(owner.write(|tx, key| key.resolve(tx)?.unwrap().end(tx, 1)));
    assert!(!owner.write(admit));
    assert!(owner.current(&owner.absence()));
}

fn fence(tx: &Transaction<'_>, key: &Key) -> Result<String> {
    tx.query_row(
        "SELECT value FROM meta WHERE key='dev.consumer-replacement:'||?",
        [&key.identity().worktree_id],
        |row| row.get(0),
    )
}

#[test]
fn same_ms_expiry_keeps_latest_replacement_but_kept_opens_do_not_advance_it() {
    use consumers::{Cleanup, ProcessId};
    use squeal_hooks::Origin;
    let dir = fixture();
    let owner = Owner::open(dir.path());
    owner.write(|tx, key| {
        let mut f = facts();
        f.process = Some(ProcessId {
            pid: 7,
            start_time: 1,
            namespace: "fixture".into(),
        });
        let peer = Key::new(&key.identity().worktree_id, "other", "main")?;
        let start = Origin::Start { source: None };
        let first = consumers::open(tx, &peer, &start, &f)?.consumer;
        let before = key.absence(tx)?.unwrap();
        let kept = consumers::open(tx, &peer, &Origin::InTurn { primed: true }, &f)?;
        assert!(kept.kept && first == kept.consumer && before.current(tx, key)?);
        let second = consumers::open(tx, &peer, &start, &f)?.consumer;
        assert!(before.current(tx, key)?);
        let prior = key.absence(tx)?.unwrap();
        let gone = Cleanup {
            gone: f.process.clone(),
            free_lock: false,
        };
        assert!(second.expire(tx, 1, &gone)?);
        assert!(prior.current(tx, key)?);
        let pin = consumers::open(tx, key, &start, &f)?.consumer;
        assert!(pin.expire(tx, 1, &gone)?);
        assert!(key.absence(tx)?.is_some());
        assert_eq!(fence(tx, key)?, format!("\"{}\"", pin.generation().0));
        assert!(!prior.current(tx, key)?);
        Ok(())
    });
}

#[test]
fn linked_root_does_not_share_evidence_and_startup_sweep_cannot_restore_it() {
    let dir = fixture();
    let root = dir.path().canonicalize().unwrap();
    git(
        &root,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--allow-empty",
            "-qm",
            "first",
        ],
    );
    let linked = root.join("peer");
    git(
        &root,
        &[
            "worktree",
            "add",
            "--detach",
            "-q",
            linked.to_str().unwrap(),
        ],
    );
    let owner = Owner::open(&root);
    owner.scratch.validate_root(&linked).unwrap();
    let peer = Key::new(
        &layout::worktree_id_of_real_path(linked.to_str().unwrap()),
        "session",
        "main",
    )
    .unwrap();
    let prior = owner.absence();
    let peer_key = peer.clone();
    let observed = prior.clone();
    owner.write(move |tx, _| {
        assert!(!observed.current(tx, &peer_key)?);
        consumers::open_at_stop(tx, &peer_key, &facts())?.unwrap();
        Ok(())
    });
    assert!(owner.current(&prior));
    let pin = owner.write(|tx, key| Ok(consumers::open_at_stop(tx, key, &facts())?.unwrap()));
    let removed = owner.write(move |tx, _| {
        let startup = squeal_hooks::Origin::Start {
            source: Some("startup".into()),
        };
        Ok(consumers::open(tx, &peer, &startup, &facts())?.removed)
    });
    assert!(removed == [pin]);
    assert!(owner.absence() != prior);
    assert!(!owner.current(&prior));
}

#[test]
fn malformed_fence_neither_matches_nor_gets_repaired_by_registration() {
    let dir = fixture();
    let owner = Owner::open(dir.path());
    let prior = owner.absence();
    for raw in [
        "null",
        "{}",
        "\"g0123\"",
        "\"g0123456789abcdef0123456789abcdeF\"",
        "\"x0123456789abcdef0123456789abcdef\"",
    ] {
        owner.write(move |tx, key| {
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES('dev.consumer-replacement:'||?,?)",
                [key.identity().worktree_id.as_str(), raw],
            )?;
            Ok(())
        });
        assert!(snapshot(&owner.scratch, Main, |tx| owner.key.absence(tx)).is_err());
        assert!(snapshot(&owner.scratch, Main, |tx| prior.current(tx, &owner.key)).is_err());
        assert!(matches!(
            owner.submit(|tx, key| consumers::open_at_stop(tx, key, &facts())),
            Completion::RolledBack { .. }
        ));
        snapshot(&owner.scratch, Main, |tx| {
            assert_eq!(fence(tx, &owner.key)?, raw);
            assert!(owner.key.resolve(tx)?.is_none());
            Ok(())
        })
        .unwrap();
    }
}

/// 032-895: `session` opens, and ends when asked to.
fn opens(tx: &Transaction<'_>, wt: &str, session: &str, ends: bool) -> Result<()> {
    let key = Key::new(wt, session, "main")?;
    let pin = consumers::open_at_stop(tx, &key, &facts())?.unwrap();
    assert!(!ends || pin.end(tx, 1)?);
    Ok(())
}

#[test]
fn openings_of_others_leave_an_absence_standing_and_an_own_one_among_them_does_not() {
    let dir = fixture();
    let owner = Owner::open(dir.path());
    owner.write(|tx, key| {
        let wt = key.identity().worktree_id.as_str();
        // From the first state of the store, then from a later one.
        for _ in 0..2 {
            let prior = key.absence(tx)?.unwrap();
            opens(tx, wt, "a", true)?;
            opens(tx, wt, "b", true)?;
            assert!(prior.current(tx, key)?);
            opens(tx, wt, "session", true)?;
            assert!(!prior.current(tx, key)?);
            opens(tx, wt, "a", true)?;
            assert!(!prior.current(tx, key)?);
        }
        Ok(())
    });
}

#[test]
fn a_chain_longer_than_the_store_keeps_or_with_a_gap_proves_nothing() {
    let dir = fixture();
    let owner = Owner::open(dir.path());
    owner.write(|tx, key| {
        let wt = key.identity().worktree_id.as_str();
        let prior = key.absence(tx)?.unwrap();
        for _ in 0..32 {
            opens(tx, wt, "a", true)?;
        }
        assert!(prior.current(tx, key)?);
        opens(tx, wt, "a", true)?;
        assert!(!prior.current(tx, key)?);

        // An older build writes only the latest replacement.
        let older = |id: char| {
            tx.execute(
                "UPDATE meta SET value=?2 WHERE key='dev.consumer-replacement:'||?1",
                [wt, &format!("\"g{}\"", id.to_string().repeat(32))],
            )
        };
        let prior = key.absence(tx)?.unwrap();
        older('1')?;
        assert!(!prior.current(tx, key)?);
        opens(tx, wt, "a", true)?;
        assert!(!prior.current(tx, key)?);
        // Its last one before the observation is a start like any other.
        older('2')?;
        let prior = key.absence(tx)?.unwrap();
        opens(tx, wt, "a", true)?;
        assert!(prior.current(tx, key)?);

        tx.execute(
            "UPDATE meta SET value='{' WHERE key='dev.consumer-replacements:'||?",
            [wt],
        )?;
        assert!(!prior.current(tx, key)?);
        opens(tx, wt, "a", true)?;
        assert!(!prior.current(tx, key)?);
        Ok(())
    });
}

/// 032-1232: a start on its way looks once. The end that a hook tells counts
/// from then on, registered or not. What only a sweep took does not.
#[test]
fn an_end_since_a_look_counts_and_a_sweep_does_not() {
    use consumers::{Cleanup, end_session};
    let dir = fixture();
    let owner = Owner::open(dir.path());
    owner.write(|tx, key| {
        let wt = key.identity().worktree_id.as_str();
        // From the first state of the store, then from a later one.
        for _ in 0..2 {
            let (look, prior) = (key.look(tx)?, key.absence(tx)?.unwrap());
            let peer = Key::new(wt, "a", "main")?;
            opens(tx, wt, "a", false)?;
            assert_eq!(end_session(tx, &peer, None, 1)?.unwrap().len(), 1);
            assert!(end_session(tx, &peer, None, 1)?.unwrap().is_empty());
            assert!(peer.ended_since(tx, &look)?);
            assert!(!key.ended_since(tx, &look)? && prior.current(tx, key)?);

            opens(tx, wt, "session", false)?;
            let old = 1 << 52;
            let pin = key.resolve(tx)?.unwrap();
            assert!(pin.expire(tx, old, &Cleanup::default())?);
            assert!(!key.ended_since(tx, &look)?);

            // Nothing is registered now, and the daemon refuses the prior.
            let prior = key.absence(tx)?.unwrap();
            assert!(end_session(tx, key, None, 1)?.unwrap().is_empty());
            assert!(key.ended_since(tx, &look)? && !prior.current(tx, key)?);
            // Resumed after that end, from its own look.
            let look = key.look(tx)?;
            opens(tx, wt, "session", false)?;
            assert!(!key.ended_since(tx, &look)?);
            assert_eq!(end_session(tx, key, None, 1)?.unwrap().len(), 1);
            assert!(key.ended_since(tx, &look)?);
        }
        Ok(())
    });
}

#[test]
fn an_end_counts_in_each_worktree_of_the_session_and_beside_a_damaged_mark() {
    use consumers::end_session;
    let dir = fixture();
    let owner = Owner::open(dir.path());
    owner.write(|tx, key| {
        let peer = Key::new("0123456789abcdef", "session", "main")?;
        let look = peer.look(tx)?;
        opens(tx, &peer.identity().worktree_id, "session", false)?;
        assert_eq!(end_session(tx, key, None, 1)?.unwrap().len(), 1);
        assert!(peer.ended_since(tx, &look)?);

        opens(tx, &key.identity().worktree_id, "session", false)?;
        tx.execute(
            "UPDATE meta SET value='{' WHERE key='dev.consumer-replacement:'||?",
            [&key.identity().worktree_id],
        )?;
        assert_eq!(end_session(tx, key, None, 1)?.unwrap().len(), 1);
        assert_eq!(fence(tx, key)?, "{");
        Ok(())
    });
}
