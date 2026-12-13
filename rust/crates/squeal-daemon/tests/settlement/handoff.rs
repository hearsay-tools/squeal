use super::*;

#[test]
fn identical_end_replaces_only_the_accepted_handoff_not_the_waiting_entry() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let (p, _) = r
        .book
        .record_wait_stamped(&p, &turn, end(), |_| Ok(true))
        .unwrap();
    assert!(r.read(|tx| c.handoff_stamp(tx)).is_none());
    let wait = r.book.wait(&p, WaitKind::Slow, end(), ()).unwrap();
    let finish = || {
        r.book
            .immediate(&p, &c, end_turn(), end(), |_| Ok(true))
            .unwrap()
    };
    let first = finish();
    let stamp = r.read(|tx| c.handoff_stamp(tx)).unwrap();
    let poll = r.book.poll(&first, &wait).unwrap();
    let before = r.read(|tx| c.read(tx, Slot::Turn));
    let current = r.read(|tx| c.handoff_stamp(tx)).unwrap();
    assert!(stamp == current);
    assert_eq!(stamp.at(), 3);
    assert_eq!(stamp.generation(), c.generation().0);
    assert_eq!(stamp.nonce().len(), 32);
    let second = finish();
    assert_eq!(first.turn(), second.turn());
    r.read(|tx| {
        assert!(turn.current(tx)?);
        assert_eq!(c.read(tx, Slot::Turn)?.stored(), before.stored());
        assert_ne!(stamp.nonce(), c.handoff_stamp(tx)?.unwrap().nonce());
        assert!(!stamp.current(tx, &c)?);
        assert!(c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode));
        Ok(())
    });
    r.book.defer(poll).unwrap();
    let guard = before.guard();
    assert!(!r.write(move |tx| consumers::apply(tx, std::slice::from_ref(&guard))));
    let exact = c.clone();
    assert!(matches!(
        r.book.immediate(&second, &c, take(), end(), move |tx| stamp
            .current(tx, &exact)),
        Err(Error::Stale)
    ));
    assert_eq!(r.read(|tx| c.turn(tx)).holds, 0);
}

fn take() -> Action {
    Action::TakeHold {
        holds: 0,
        handoff_ms: 3,
        revision: 0,
    }
}

fn finish(r: &Rig, name: &str) -> (Pin, consumers::Pin, consumers::HandoffStamp) {
    let (p, c) = r.register(name);
    let p = r
        .book
        .immediate(&p, &c, end_turn(), end(), |_| Ok(true))
        .unwrap();
    let stamp = r.read(|tx| c.handoff_stamp(tx)).unwrap();
    (p, c, stamp)
}

#[test]
fn silence_trim_and_counts_retain_the_handoff_but_a_new_end_without_one_clears_it() {
    let r = Rig::new();
    let (p, c, stamp) = finish(&r, "one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let lease = r.book.reserve(&p, end()).unwrap();
    let retained = r.read(|tx| {
        Bundle::new(&c)
            .heard_at_stop(tx, false)?
            .stay_idle_at_stop(tx)
    });
    let p = r
        .book
        .silent(lease, retained, 4, end(), |_| Ok(true))
        .unwrap()
        .pin;
    let mut next = handoff();
    next.owed.clear();
    let act = |action| {
        let exact = c.clone();
        r.book
            .immediate(&p, &c, action, end(), move |tx| stamp.current(tx, &exact))
            .unwrap()
    };
    act(Action::Trim {
        prior: handoff(),
        next: next.clone(),
    });
    act(Action::CountHold { holds: 0 });
    next.handoff_ms = None;
    act(Action::End {
        idle: next,
        at_revision: Some(0),
    });
    r.read(|tx| {
        assert!(turn.current(tx)?);
        assert!(!stamp.current(tx, &c)?);
        assert!(c.handoff_stamp(tx)?.is_none());
        assert_eq!(c.turn(tx)?.holds, 1);
        Ok(())
    });
}

#[test]
fn every_active_takeover_forgets_the_handoff() {
    for action in [
        Action::Prompt,
        Action::Resume,
        take(),
        Action::Deny {
            revision: 0,
            resume: true,
        },
    ] {
        let r = Rig::new();
        let (p, c, stamp) = finish(&r, "one");
        let exact = c.clone();
        let next = r
            .book
            .immediate(&p, &c, action, end(), move |tx| stamp.current(tx, &exact))
            .unwrap();
        assert_ne!(next.turn(), p.turn());
        r.read(|tx| {
            assert!(c.turn(tx)?.idle.is_none());
            assert!(c.handoff_stamp(tx)?.is_none());
            assert!(!stamp.current(tx, &c)?);
            Ok(())
        });
    }
}

#[test]
fn held_wake_forgets_both_halves_only_on_committed_acceptance() {
    let r = Rig::new();
    let (p, c, stamp) = finish(&r, "one");
    for (accept, rollback) in [(false, false), (true, true), (true, false)] {
        let lease = r.book.reserve(&p, end()).unwrap();
        let mut wake = r.read(|tx| Bundle::new(&c).wake(tx));
        if rollback {
            let clear = r.read(|tx| c.read(tx, Slot::RegistrationOwed)).clear();
            wake = wake
                .registration(clear, |tx, c| {
                    assert!(c.turn(tx)?.idle.is_none());
                    assert!(c.handoff_stamp(tx)?.is_none());
                    Err(rusqlite::Error::InvalidQuery)
                })
                .unwrap();
        }
        let report = r.book.offer(lease, wake).unwrap();
        let vote = r.book.verdict(&p, &report, accept, 4, end());
        if rollback {
            assert!(matches!(vote, Err(Error::RolledBack)));
        } else {
            assert_eq!(vote.unwrap().is_some(), accept);
        }
        r.read(|tx| {
            assert_eq!(stamp.current(tx, &c)?, !accept || rollback);
            assert_eq!(c.turn(tx)?.idle.is_some(), !accept || rollback);
            Ok(())
        });
    }
}

#[test]
fn missing_or_malformed_halves_never_authorize_or_silently_repair_a_turn() {
    let r = Rig::new();
    let (p, c, stamp) = finish(&r, "one");
    let key = format!("dev.consumer-handoff:{}", r.root);
    let raw: String =
        r.read(|tx| tx.query_row("SELECT value FROM meta WHERE key=?", [&key], |r| r.get(0)));
    // Deliberate fixture-only corruption. All normal handoffs use Action::End.
    let corrupt = |prefix: &str, value: String| {
        let name = format!("{prefix}:{}", r.root);
        assert_eq!(
            r.write(move |tx| tx.execute("UPDATE meta SET value=? WHERE key=?", (&value, &name))),
            1
        );
        r.read(|tx| {
            assert!(c.handoff_stamp(tx).is_err());
            assert!(stamp.current(tx, &c).is_err());
            assert!(c.read(tx, Slot::Turn).is_err());
            Ok(())
        });
        assert!(matches!(
            r.book.immediate(&p, &c, end_turn(), end(), |_| Ok(true)),
            Err(Error::RolledBack)
        ));
    };
    for value in [
        "{}".into(),
        "[".into(),
        raw.replace(stamp.generation(), "g0"),
        raw.replace(stamp.nonce(), &"A".repeat(32)),
        raw.replace(":3", ":03"),
        raw.replace(":3", ":4"),
    ] {
        corrupt("dev.consumer-handoff", value);
    }
    r.write(move |tx| tx.execute("UPDATE meta SET value=? WHERE key=?", (&raw, &key)));
    assert!(r.read(|tx| stamp.current(tx, &c)));
    for turn in [
        r#"{}"#,
        r#"{"one\nmain":{"turn":"in-turn","handoff":{"at":3}}}"#,
        r#"{"one\nmain":{"turn":"idle","handoff":{"at":"3"}}}"#,
    ] {
        corrupt("turn", turn.into());
    }
}

#[test]
fn replacement_expiry_and_linked_session_sweep_remove_only_the_target() {
    for how in ["repeat", "expiry", "linked"] {
        let r = Rig::new();
        let (p, c, stamp) = finish(&r, "one");
        let (_, other, peer) = finish(&r, "peer");
        r.book.revoke(&p).unwrap();
        r.book.drain().unwrap();
        let old = c.clone();
        r.write(move |tx| {
            let facts = Facts::new(1, Harness::ClaudeCode);
            match how {
                "repeat" => {
                    let next = old.repeat_owed(tx, &facts)?.unwrap();
                    assert_eq!(next.registered_at(), old.registered_at());
                    assert!(next.handoff_stamp(tx)?.is_none());
                    assert!(!stamp.current(tx, &next)?);
                }
                "expiry" => assert!(old.expire(tx, 43_200_002, &consumers::Cleanup::default())?),
                _ => {
                    // A second synthetic worktree ID in this clone's Main.
                    let linked = Key::new("linked", "one", "main")?;
                    let origin = Origin::Start {
                        source: Some("resume".into()),
                    };
                    let opened = consumers::open(tx, &linked, &origin, &facts)?;
                    assert!(opened.removed == [old.clone()]);
                }
            }
            Ok(())
        });
        r.read(|tx| {
            assert!(!stamp.current(tx, &c)?);
            assert!(c.handoff_stamp(tx).is_err());
            assert!(peer.current(tx, &other)?);
            let key = format!("dev.consumer-handoff:{}", r.root);
            let raw: String =
                tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))?;
            assert_eq!(
                squeal_json::parse(&raw).unwrap().as_object().unwrap().len(),
                1
            );
            Ok(())
        });
    }
}
