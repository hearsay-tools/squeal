use super::*;

fn policy(e: &WorktreeEnv, ext: &External) -> Policy {
    Policy::read(
        e,
        ext,
        &Sides {
            code: None,
            lint: false,
            not_measured: vec![],
        },
    )
    .unwrap()
}

#[test]
fn rekey_trims_only_the_changed_file_and_the_next_snapshot_observes_a_failure() {
    let (_tmp, s, _guard, w, e) = fixture();
    fs::write(e.root().join("squeal.config.json"),r#"{"checks":[{"name":"earlier","runner":"vitest","tests":["**/b"],"at":"stop"},{"name":"later","runner":"vitest","tests":["**/a"],"at":"stop","after":["earlier"]}]}"#).unwrap();
    let pin = register(&w, &e);
    let ext = external(&s, &e);
    let policy = policy(&e, &ext);
    let p = pin.clone();
    let id = ext.worktree().to_owned();
    write(&w, move |tx| {
        tx.execute(
            "INSERT INTO revisions VALUES(?,1,5,NULL,0,'watch','[]')",
            [&id],
        )?;
        tx.execute("INSERT INTO meta VALUES(?,'0')", [format!("refined.{id}")])?;
        for path in ["b", "a"] {
            tx.execute(
                "INSERT INTO test_file_keys VALUES(?,'app',?,'K',1,'queued')",
                (&id, path),
            )?;
        }
        let a = "app\0a";
        let b = "app\0b";
        let idle = consumers::Idle {
            files: vec![a.into(), b.into()],
            keys: Some(vec![
                (a.into(), Some("K".into())),
                (b.into(), Some("K".into())),
            ]),
            revision: Some(1),
            handoff_at: Some(5),
            new_files: true,
        };
        assert!(consumers::apply(
            tx,
            &[p.patch(
                tx,
                Change::Turn(consumers::Turn {
                    idle: Some(idle),
                    holds: 1
                })
            )?]
        )?);
        Ok(())
    });
    let read =
        || writer::snapshot(&s, StoreKind::Main, |tx| history(tx, &pin, &ext, &policy)).unwrap();
    let before = read();
    assert_eq!(before.required().tests, ["earlier", "later"]);
    assert_eq!(before.required().open_tests, ["later", "earlier"]);
    assert!(before.required().refining && before.fast.lane_pending);
    assert_eq!(
        before.pending_before("later"),
        (false, vec![("earlier", 1)])
    );
    assert_eq!(before.view(None).handoff_ms, Some(5));
    assert_eq!(
        before.end_turn(true, Some(5)),
        *before.idle.as_ref().unwrap()
    );
    write(&w, |tx| {
        tx.execute("UPDATE test_file_keys SET key='L' WHERE path='b'", [])
    });
    assert!(
        !writer::snapshot(&s, StoreKind::Main, |tx| before.guard.revalidate(tx, &ext)).unwrap()
    );
    let next = read();
    let mut waiter = stop::IdleWait::new(0, 1000, Some(7));
    let poll = |waiter: &mut stop::IdleWait, f: &stop_facts::Facts<'_>| {
        waiter.poll(
            25,
            Some(&f.view(None)),
            f.idle.as_ref().unwrap(),
            &f.files(),
            &f.entries(),
        )
    };
    let stop::IdleAction::Pending {
        trim: Some(trim), ..
    } = poll(&mut waiter, &next)
    else {
        panic!("expected trim")
    };
    assert_eq!(trim.owed.len(), 1);
    assert!(trim.owed.contains_key(&"app\0a".into()));
    let p = pin.clone();
    write(&w, move |tx| {
        let mut turn = p.turn(tx)?;
        let idle = turn.idle.as_mut().unwrap();
        idle.files.truncate(1);
        idle.keys.as_mut().unwrap().truncate(1);
        assert!(consumers::apply(tx, &[p.patch(tx, Change::Turn(turn))?])?);
        Ok(())
    });
    let id = ext.worktree().to_owned();
    write(&w, move |tx| {
        tx.execute("UPDATE test_file_keys SET pending=NULL WHERE path='a'", [])?;
        tx.execute("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','a','case',0,1)",[])?;
        tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity,observed_at,summary) VALUES(?,1,'fail','stale',1,'failed')",[&id])?;
        Ok(())
    });
    let after = read();
    assert_eq!(poll(&mut waiter, &after), stop::IdleAction::Wake(vec![0]));
    assert!(!after.fast.current_failure && after.untold_indices().is_empty());
    w.close().unwrap();
}

#[test]
fn registration_requires_the_same_scan_or_a_matching_clean_tree() {
    let (_tmp, s, _guard, w, e) = fixture();
    let head = stop_facts::clean_head(&s, &e, deadline()).unwrap();
    let pin = register(&w, &e);
    let ext = external(&s, &e);
    let policy = policy(&e, &ext);
    write(&w, move |tx| {
        let key = format!("revision-registered:{}", ext.worktree());
        tx.execute(
            "UPDATE meta SET value=? WHERE key=?",
            (
                format!(r#"{{"s\nmain":{{"since":0,"gaps":[],"scanned":1,"head":"{head}"}}}}"#),
                key,
            ),
        )?;
        tx.execute("UPDATE worktrees SET daemon_socket='scratch',daemon_started_at=1,daemon_heartbeat_at=1,daemon_heartbeat_interval_ms=10,daemon_version='v'",[])?;
        let f = history(tx, &pin, &ext, &policy)?;
        assert!(f.view(None).unchanged() && !f.view(None).needs_tree());
        tx.execute("UPDATE worktrees SET daemon_started_at=2", [])?;
        assert!(!f.guard.revalidate(tx, &ext)?);
        let next = history(tx, &pin, &ext, &policy)?;
        assert!(next.view(None).needs_tree() && !next.view(None).unchanged());
        assert!(next.view(Some(&head)).unchanged());
        assert!(!next.view(Some("other")).unchanged());
        assert!(pin.expire(tx, 50_000_000, &consumers::Cleanup::default())?);
        assert!(!next.guard.revalidate(tx, &ext)?);
        // Pre-registration Stop can check preserved facts but cannot act on a dead pin.
        let saved = stop_facts::edit_proof(tx, pin.key())?;
        assert_eq!(saved.edits(None).since, Some(0));
        assert_eq!(saved.edits(None).registered_head, Some(head.as_str()));
        assert_eq!(
            stop_facts::code_seen_up_to(tx, pin.key())?.unwrap().scanned,
            Some(1.)
        );
        Ok(())
    });
    w.close().unwrap();
}

#[test]
fn a_queued_file_without_a_key_is_not_a_pending_check() {
    let (_tmp, s, _guard, w, e) = fixture();
    let pin = register(&w, &e);
    let ext = external(&s, &e);
    let policy = policy(&e, &ext);
    write(&w, move |tx| {
        let id = ext.worktree();
        tx.execute(
            "INSERT INTO test_file_keys VALUES(?,'app','a',NULL,0,'queued')",
            [id],
        )?;
        tx.execute("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','a','case',0,1)",[])?;
        tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity,observed_at,summary) VALUES(?,1,'fail','stale',0,'failed')",[id])?;
        let f = history(tx, &pin, &ext, &policy)?;
        assert!(f.end_turn(true, None).owed.is_empty());
        tx.execute("UPDATE known_states SET validity='pending'", [])?;
        let next = history(tx, &pin, &ext, &policy)?;
        assert_eq!(
            next.end_turn(true, None).owed[&"app\0a".into()],
            stop::Saved::Key(None)
        );
        assert!(next.fast.fast_pending);
        Ok(())
    });
    w.close().unwrap();
}
