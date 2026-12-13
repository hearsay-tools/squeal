use super::*;
use squeal_daemon::settlement::observer::Hold;

#[test]
fn post_commit_lost_ticket_quarantines_receipt_and_never_issues_again() {
    // As in sides::pause: a successful writer drops job captures between
    // COMMIT and acknowledgement, not inside the SQL transaction.
    struct Cut(std::sync::mpsc::Receiver<()>);
    impl Drop for Cut {
        fn drop(&mut self) {
            let _ = self.0.recv_timeout(Duration::from_secs(5));
        }
    }
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let (p, issued) = r
        .book
        .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
        .unwrap();
    let (release, wait) = std::sync::mpsc::channel();
    let cut = Cut(wait);
    let by = Instant::now() + Duration::from_millis(300);
    assert!(matches!(
        r.book
            .consume_observer(&p, &turn, binding(), issued.a, by, move |_| {
                let _retain = &cut;
                Ok(true)
            }),
        Err(Error::Ambiguous)
    ));
    assert!(rows(&r).is_empty());
    assert!(matches!(
        r.book
            .consume_observer(&p, &turn, binding(), issued.a, end(), |_| Ok(true)),
        Err(Error::Busy)
    ));
    r.book.revoke(&p).unwrap();
    release.send(()).unwrap();
    r.book.drain().unwrap();
    let (q, local) = peer(&r, &c, canonical_root(&r));
    assert!(matches!(
        q.consume_observer(&local, &turn, binding(), issued.a, end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
}

#[test]
fn queued_issue_expires_before_the_job_and_no_wait_or_secret_escapes() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let release = crate::sides::pause(&r, StoreKind::Main);
    let by = Instant::now() + Duration::from_millis(150);
    assert!(matches!(
        r.book
            .record_wait_issue(&p, &turn, binding(), by, |_| Ok(true)),
        Err(Error::Ambiguous)
    ));
    assert!(matches!(
        r.book
            .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true)),
        Err(Error::Busy)
    ));
    r.book.revoke(&p).unwrap();
    release.send(()).unwrap();
    r.book.drain().unwrap();
    assert!(rows(&r).is_empty());
    assert!(r.read(|tx| c.read(tx, Slot::StopWait)).stored().is_none());
}

#[test]
fn malformed_and_missing_evidence_are_not_repaired_by_issue_or_burn() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let (q, d) = r.register("two");
    let second = r.read(|tx| d.turn_stamp(tx));
    assert!(matches!(
        r.book
            .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(false)),
        Err(Error::Stale)
    ));
    let (p, issued) = r
        .book
        .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
        .unwrap();
    let burn = || {
        r.book
            .consume_observer(&p, &turn, binding(), issued.a, end(), |_| Ok(true))
    };
    let original = rows(&r).pop().unwrap();
    let mut changed = original.clone();
    let last = changed.pop().unwrap();
    changed.push(if last == 'a' { 'b' } else { 'a' });
    for damage in [changed, "x".repeat(1025), "".to_owned()] {
        r.write(move |tx| {
            tx.execute(
                "UPDATE meta SET value=? WHERE key='dev.observer:00'",
                [&damage],
            )
        });
        assert!(matches!(burn(), Err(Error::RolledBack)));
        assert!(matches!(
            r.book
                .record_wait_issue(&q, &second, binding(), end(), |_| Ok(true)),
            Err(Error::RolledBack)
        ));
        assert!(r.read(|tx| d.read(tx, Slot::StopWait)).stored().is_none());
    }
    r.write(move |tx| {
        tx.execute(
            "UPDATE meta SET value=? WHERE key='dev.observer:00'",
            [&original],
        )?;
        tx.execute("DELETE FROM meta WHERE key GLOB 'stop-wait:*'", [])
    });
    assert!(matches!(burn(), Err(Error::Stale)));
    assert_eq!(rows(&r).len(), 1);
}

#[test]
fn private_hold_is_atomic_with_burn_and_turn_rotation() {
    for overflow in [false, true] {
        let r = Rig::new();
        let (p, c) = r.register("one");
        if overflow {
            // Corrupt the fixture at the counter limit so advance_turn fails
            // *after* applying TakeHold. The entire job must roll back.
            let key = format!("dev.consumer-turn:{}", r.root);
            let value = format!(r#"{{"one\nmain":"{}:{}"}}"#, c.generation().0, u64::MAX);
            r.write(move |tx| tx.execute("UPDATE meta SET value=? WHERE key=?", [&value, &key]));
        }
        let turn = r.read(|tx| c.turn_stamp(tx));
        let (p, issued) = r
            .book
            .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
            .unwrap();
        let p = r
            .book
            .immediate(
                &p,
                &c,
                Action::End {
                    idle: squeal_hooks::stop::Idle {
                        revision: Some(0),
                        handoff_ms: Some(3),
                        ..Default::default()
                    },
                    at_revision: Some(0),
                },
                end(),
                |_| Ok(true),
            )
            .unwrap();
        let hold = Hold {
            holds: 0,
            handoff_ms: 3,
            revision: 0,
        };
        let result =
            r.book
                .finish_observer(&p, &turn, binding(), (issued, Some(hold)), end(), |_| {
                    Ok(true)
                });
        let now = r.read(|tx| c.turn(tx));
        if overflow {
            assert!(matches!(result, Err(Error::RolledBack)));
            assert_eq!(rows(&r).len(), 1);
            assert!(now.idle.is_some() && now.holds == 0);
            assert!(r.read(|tx| turn.current(tx)));
        } else {
            assert_eq!(result.unwrap().turn(), p.turn() + 1);
            assert!(rows(&r).is_empty());
            assert!(now.idle.is_none() && now.holds == 1);
            assert!(!r.read(|tx| turn.current(tx)));
        }
    }
}

#[test]
fn neither_a_failed_guard_nor_a_swapped_terminal_pair_can_burn() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let issue = || {
        r.book
            .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
            .unwrap()
            .1
    };
    let mut one = issue();
    let two = issue();
    let original = rows(&r);
    one.b = two.b;
    assert!(matches!(
        r.book
            .finish_observer(&p, &turn, binding(), (one, None), end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
    assert!(matches!(
        r.book
            .consume_observer(&p, &turn, binding(), two.a, end(), |_| Ok(false)),
        Err(Error::Stale)
    ));
    assert!(matches!(
        r.book
            .consume_observer(&p, &turn, binding(), two.a, end(), |_| Err(
                rusqlite::Error::InvalidQuery
            )),
        Err(Error::RolledBack)
    ));
    assert!(rows(&r) == original);
}

#[test]
fn issue_can_synchronize_with_fast_preparation_but_cannot_replace_it() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let lease = r.book.reserve(&p, end()).unwrap();
    let (_, issued) = r
        .book
        .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true))
        .unwrap();
    assert!(matches!(
        r.book
            .consume_observer(&p, &turn, binding(), issued.a, end(), |_| Ok(true)),
        Err(Error::Busy)
    ));
    r.book.release(lease).unwrap();
    r.book
        .consume_observer(&p, &turn, binding(), issued.a, end(), |_| Ok(true))
        .unwrap();
    let (p, child) = r.register_agent("one", "other");
    let turn = r.read(|tx| child.turn_stamp(tx));
    assert!(matches!(
        r.book
            .record_wait_issue(&p, &turn, binding(), end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
    assert!(rows(&r).is_empty());
}
