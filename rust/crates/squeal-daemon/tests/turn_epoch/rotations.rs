use super::*;
use squeal_daemon::{consumers::Slot, receipts::WaitKind, settlement::Bundle};
use squeal_hooks::stop::Saved;

impl Owner {
    fn expect_epoch(&self, c: &consumers::Pin, n: u64) {
        self.read(|tx| {
            let raw: String = tx.query_row(
                "SELECT value FROM meta WHERE key=?",
                [format!("dev.consumer-turn:{}", self.root)],
                |r| r.get(0),
            )?;
            let row = squeal_json::parse(&raw).unwrap();
            assert_eq!(row["s\nmain"], format!("{}:{n}", c.generation().0).as_str());
            Ok(())
        });
    }
}

#[test]
fn only_the_immediate_actions_that_rotate_the_live_pin_advance_exactly_once() {
    let dir = fixture();
    let a = Owner::open(dir.path(), "a");
    let c = a.register("s");
    let mut p = a.enroll(&c);
    let prior = Idle {
        owed: [("a\0x".into(), Saved::Key(None))].into(),
        revision: Some(0),
        handoff_ms: Some(1),
        ..Default::default()
    };
    let next = Idle {
        owed: Default::default(),
        ..prior.clone()
    };
    let mut n = 0;
    for (action, rotates) in [
        (Action::ResetPrompt, true), // already zero, idle unchanged
        (Action::RecordWait, false),
        (
            Action::End {
                idle: prior.clone(),
                at_revision: Some(0),
            },
            false,
        ),
        (Action::Trim { prior, next }, false),
        (Action::Seen(1), false),
        (Action::Leaving(Some(1)), false),
        (Action::CountHold { holds: 0 }, false),
        (
            Action::TakeHold {
                holds: 1,
                handoff_ms: 1,
                revision: 0,
            },
            true,
        ),
        (Action::Resume, false),
        (Action::Prompt, true),
        (Action::Prompt, true), // no public slot change
        (idle(), false),
        (Action::Resume, true),
    ] {
        let stamp = a.stamp(&c);
        p = a.act(&p, &c, action);
        n += u64::from(rotates);
        assert_eq!(p.turn(), n);
        a.expect_epoch(&c, n);
        assert_eq!(a.read(|tx| stamp.current(tx)), !rotates);
    }
    a.act(&p, &c, idle());
    let lease = a.book.reserve(&p, end()).unwrap();
    let deny = Action::Deny {
        revision: 0,
        resume: true,
    };
    let p = a
        .book
        .immediate_reserved(lease, &c, deny, end(), |_| Ok(true))
        .unwrap();
    assert_eq!(p.turn(), n + 1);
    a.expect_epoch(&c, n + 1);
}

#[test]
fn cancellation_loss_and_stale_votes_leave_the_exact_epoch_for_a_real_wake() {
    let dir = fixture();
    let a = Owner::open(dir.path(), "a");
    let c = a.register("s");
    let p = a.enroll(&c);
    let wait = a.book.wait(&p, WaitKind::Idle, end(), ()).unwrap();
    let poll = a.book.poll(&p, &wait).unwrap();
    a.book.cancel(&p, &wait).unwrap();
    assert!(a.book.claim(poll, end()).is_err());
    a.expect_epoch(&c, 0);
    let offer = || {
        let lease = a.book.reserve(&p, end()).unwrap();
        let bundle = a.read(|tx| Bundle::new(&c).wake(tx));
        a.book.offer(lease, bundle).unwrap()
    };
    let id = offer();
    assert!(a.book.verdict(&p, &id, false, 1, end()).unwrap().is_none());
    a.expect_epoch(&c, 0);
    let id = offer();
    a.act(&p, &c, Action::CountHold { holds: 0 });
    assert!(matches!(
        a.book.verdict(&p, &id, true, 1, end()),
        Err(Error::Stale)
    ));
    a.expect_epoch(&c, 0);
    let id = offer();
    let accepted = a.book.verdict(&p, &id, true, 1, end()).unwrap().unwrap();
    assert_eq!(accepted.pin.turn(), 1);
    assert!(a.book.verdict(&p, &id, true, 1, end()).is_err());
    a.expect_epoch(&c, 1);
}

#[test]
fn silent_and_fast_takeovers_rotate_but_active_contact_and_counts_do_not() {
    let dir = fixture();
    let a = Owner::open(dir.path(), "a");
    let c = a.register("s");
    let mut p = a.enroll(&c);
    for allow in [false, true, true] {
        let lease = a.book.reserve(&p, end()).unwrap();
        let silent = a.read(|tx| Bundle::new(&c).heard(tx, false));
        let result = a.book.silent(lease, silent, 1, end(), move |_| Ok(allow));
        if allow {
            p = result.unwrap().pin;
        } else {
            assert!(matches!(result, Err(Error::Stale)));
        }
        a.expect_epoch(&c, u64::from(allow));
    }
    a.act(&p, &c, idle());
    for holds in [0, 1] {
        let lease = a.book.reserve(&p, end()).unwrap();
        let counted = a.read(|tx| {
            Bundle::new(&c)
                .heard_at_stop(tx, true)?
                .count_at_stop(tx, holds, |_| Ok(true))
        });
        let id = a.book.offer(lease, counted).unwrap();
        p = a
            .book
            .verdict(&p, &id, true, 1, end())
            .unwrap()
            .unwrap()
            .pin;
        assert_eq!(p.turn(), 2);
        a.expect_epoch(&c, 2);
    }
}

#[test]
fn failure_after_takeover_rolls_back_contact_turn_debt_and_stamp() {
    let dir = fixture();
    let a = Owner::open(dir.path(), "a");
    let c = a.register("s");
    let p = a.enroll(&c);
    let initial = a.stamp(&c);
    let lease = a.book.reserve(&p, end()).unwrap();
    let (wake, debt) = a.read(|tx| {
        Ok((
            Bundle::new(&c).wake(tx)?,
            c.read(tx, Slot::RegistrationOwed)?,
        ))
    });
    let bundle = wake
        .registration(debt.clear(), |_, _| Err(rusqlite::Error::InvalidQuery))
        .unwrap();
    let id = a.book.offer(lease, bundle).unwrap();
    assert!(matches!(
        a.book.verdict(&p, &id, true, 2, end()),
        Err(Error::RolledBack)
    ));
    a.read(|tx| {
        assert!(initial.current(tx)?);
        assert!(c.turn(tx)?.idle.is_some());
        assert!(c.read(tx, Slot::RegistrationOwed)?.stored().is_some());
        let times = tx.query_row(
            "SELECT last_seen_at,last_delivered_at FROM consumers",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?)),
        )?;
        assert_eq!(times, (1, None));
        Ok(())
    });
    a.act(&p, &c, Action::Resume);
    a.expect_epoch(&c, 1);
}

#[test]
fn bad_stamps_refuse_reads_and_roll_back_writes_without_repair_or_wrap() {
    let dir = fixture();
    let a = Owner::open(dir.path(), "a");
    let old = a.register("s");
    let c = a.register("s");
    let p = a.enroll(&c);
    let initial = a.stamp(&c);
    let stamp_key = || format!("dev.consumer-turn:{}", a.root);
    let replace = |raw: String| {
        let key = stamp_key();
        a.write(move |tx| {
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
                [&key, &raw],
            )
        });
    };
    let key = stamp_key();
    a.write(move |tx| tx.execute("DELETE FROM meta WHERE key=?", [&key]));
    let check = || {
        a.read(|tx| {
            assert!(c.turn_stamp(tx).is_err());
            assert!(initial.current(tx).is_err());
            Ok(())
        });
        assert!(matches!(
            a.book
                .immediate(&p, &c, Action::Prompt, end(), |_| Ok(true)),
            Err(Error::RolledBack)
        ));
        assert!(a.read(|tx| c.turn(tx)).idle.is_some());
    };
    check();
    let row = |g: &str, n: &str| format!(r#"{{"s\nmain":"{g}:{n}"}}"#);
    let g = &c.generation().0;
    for raw in [
        "{}".into(),
        "[".into(),
        r#"{"s\nmain":0}"#.into(),
        row(&old.generation().0, "0"),
        row(g, "+1"),
        row(g, "00"),
        row(g, "18446744073709551616"),
    ] {
        replace(raw.clone());
        check();
        let after: String = a.read(|tx| {
            tx.query_row("SELECT value FROM meta WHERE key=?", [stamp_key()], |r| {
                r.get(0)
            })
        });
        assert_eq!(after, raw);
    }
    replace(row(g, &(u64::MAX - 1).to_string()));
    let last = a.act(&p, &c, Action::ResetPrompt);
    a.expect_epoch(&c, u64::MAX);
    let max = a.stamp(&c);
    assert!(matches!(
        a.book
            .immediate(&last, &c, Action::Prompt, end(), |_| Ok(true)),
        Err(Error::RolledBack)
    ));
    assert!(a.read(|tx| max.current(tx)));
    assert!(a.read(|tx| c.turn(tx)).idle.is_some());
}
