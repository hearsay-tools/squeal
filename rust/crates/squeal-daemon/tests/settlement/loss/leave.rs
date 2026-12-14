use super::*;
use squeal_daemon::consumers::LeaveStamp;

fn mark(r: &Rig, p: &Pin, c: &consumers::Pin) -> LeaveStamp {
    let (next, stamp) = r.book.mark_leaving(p, c, 3, end(), |_| Ok(true)).unwrap();
    assert_eq!(next.turn(), p.turn());
    assert_eq!(stamp.at(), 3);
    assert!(r.read(|tx| stamp.current(tx, c)));
    stamp
}

#[test]
fn equal_timestamp_after_prelude_must_not_retarget_the_departure() {
    let r = Rig::new();
    let (p, c) = paid_agent(&r, "child");
    let first = mark(&r, &p, &c);
    let lease = r.book.reserve(&p, end()).unwrap();
    let bundle = r.read(|tx| news(tx, &c, true));
    let second = mark(&r, &p, &c);
    assert!(first != second);
    r.read(|tx| {
        assert!(
            bundle
                .end_marked_child_after_acceptance(tx, first, |_| Ok(true))
                .is_err()
        );
        assert!(
            news(tx, &c, true)?
                .clear_marked_at_stop(tx, first, |_| Ok(true))
                .is_err()
        );
        Ok(())
    });
    r.book.release(lease).unwrap();
    assert_news(&r, &c, false);
}

fn offer(
    r: &Rig,
    p: &Pin,
    c: &consumers::Pin,
    stamp: LeaveStamp,
    block: bool,
) -> squeal_hooks::ReportId {
    let lease = r.book.reserve(p, end()).unwrap();
    let bundle = r.read(|tx| {
        let stop = news(tx, c, true)?;
        if block {
            stop.clear_marked_at_stop(tx, stamp, |_| Ok(true))
        } else {
            stop.end_marked_child_after_acceptance(tx, stamp, |_| Ok(true))
        }
    });
    r.book.offer(lease, bundle).unwrap()
}

#[test]
fn equal_timestamp_after_offer_defeats_both_clear_and_departure() {
    for block in [true, false] {
        let r = Rig::new();
        let (p, c) = paid_agent(&r, "child");
        let before = r.read(|tx| c.turn_stamp(tx));
        let first = mark(&r, &p, &c);
        let id = offer(&r, &p, &c, first, block);
        let next = mark(&r, &p, &c);
        assert!(matches!(
            r.book.verdict(&p, &id, true, 5, end()),
            Err(Error::Stale)
        ));
        assert_news(&r, &c, false);
        assert!(r.read(|tx| next.current(tx, &c)));
        assert!(r.read(|tx| before.current(tx)));
    }
}

#[test]
fn only_a_positive_vote_clears_a_block_or_returns_a_departure_on_the_new_pin() {
    for block in [true, false] {
        let r = Rig::new();
        let (p, c) = paid_agent(&r, "child");
        let stamp = mark(&r, &p, &c);
        let id = offer(&r, &p, &c, stamp, block);
        // No verdict (lost output) does not release the report or authorize a write.
        assert!(r.book.reserve(&p, end()).is_err());
        assert_news(&r, &c, false);
        assert!(r.read(|tx| stamp.current(tx, &c)));
        assert!(r.book.verdict(&p, &id, false, 5, end()).unwrap().is_none());
        assert!(matches!(
            r.book.verdict(&p, &id, true, 5, end()),
            Err(Error::Stale)
        ));
        assert_news(&r, &c, false);
        assert!(r.read(|tx| stamp.current(tx, &c)));

        let id = offer(&r, &p, &c, stamp, block);
        let settled = r.book.verdict(&p, &id, true, 5, end()).unwrap().unwrap();
        assert_news(&r, &c, true);
        assert_eq!(settled.pin.turn(), p.turn() + 1);
        assert_eq!(settled.end_child, !block);
        assert!(settled.leave == (!block).then_some(stamp));
        assert!(r.read(|tx| c.leave_stamp(tx)) == settled.leave);
    }
}

#[test]
fn prelude_requires_the_original_child_pin_and_a_committed_job() {
    let r = Rig::new();
    let (main, parent) = r.register("parent");
    let (p, c) = r.register_agent("a", "child");
    let active = r
        .book
        .immediate(&p, &c, Action::Resume, end(), |_| Ok(true))
        .unwrap();
    for (pin, consumer) in [(&main, &parent), (&main, &c), (&p, &c)] {
        assert!(matches!(
            r.book.mark_leaving(pin, consumer, 3, end(), |_| Ok(true)),
            Err(Error::Stale)
        ));
    }
    assert!(matches!(
        r.book.mark_leaving(&active, &c, 3, end(), |_| Ok(false)),
        Err(Error::Stale)
    ));
    assert!(matches!(
        r.book.mark_leaving(&active, &c, -1, end(), |_| Ok(true)),
        Err(Error::RolledBack)
    ));
    assert!(r.read(|tx| c.leave_stamp(tx)).is_none());
    let turn = r.read(|tx| c.turn_stamp(tx));
    let stamp = mark(&r, &active, &c);
    assert!(r.read(|tx| turn.current(tx)));
    let resumed = r
        .book
        .immediate(&active, &c, Action::Resume, end(), |_| Ok(true))
        .unwrap();
    assert_eq!(resumed.turn(), active.turn());
    assert!(r.read(|tx| c.leave_stamp(tx)).is_none());
    r.read(|tx| {
        assert!(
            news(tx, &c, true)?
                .end_marked_child_after_acceptance(tx, stamp, |_| Ok(true))
                .is_err()
        );
        Ok(())
    });
}

#[test]
fn marked_offer_requires_a_single_delivered_stop_and_its_original_priors() {
    let r = Rig::new();
    let (p, c) = paid_agent(&r, "child");
    let stamp = mark(&r, &p, &c);
    let build = |tx: &Transaction<'_>| {
        news(tx, &c, true)?.end_marked_child_after_acceptance(tx, stamp, |_| Ok(true))
    };
    r.read(|tx| {
        assert!(
            news(tx, &c, true)?
                .end_marked_child_after_acceptance(tx, stamp, |_| Ok(false))
                .is_err()
        );
        assert!(
            news(tx, &c, false)?
                .end_marked_child_after_acceptance(tx, stamp, |_| Ok(true))
                .is_err()
        );
        assert!(
            build(tx)?
                .clear_marked_at_stop(tx, stamp, |_| Ok(true))
                .is_err()
        );
        Ok(())
    });
    let mut conflicting = r.read(build);
    conflicting
        .patches
        .push(r.read(|tx| Ok(c.read(tx, Slot::Leaving)?.clear())));
    for invalid in [conflicting, r.read(build).end_child_after_acceptance()] {
        let lease = r.book.reserve(&p, end()).unwrap();
        assert!(matches!(r.book.offer(lease, invalid), Err(Error::Stale)));
    }
    let mut huge = r.read(build);
    huge.patches
        .reserve(2 * 1024 * 1024 / size_of::<consumers::Patch>() + 1);
    let lease = r.book.reserve(&p, end()).unwrap();
    assert!(matches!(r.book.offer(lease, huge), Err(Error::TooLarge)));
    let lease = r.book.reserve(&p, end()).unwrap();
    assert!(matches!(
        r.book.silent(lease, r.read(build), 5, end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
    assert_news(&r, &c, false);
}

#[test]
fn damaged_stamp_refuses_offer_and_rolls_back_an_in_flight_vote() {
    let r = Rig::new();
    let (p, c) = paid_agent(&r, "child");
    let stamp = mark(&r, &p, &c);
    let id = offer(&r, &p, &c, stamp, false);
    let key = format!("dev.consumer-leave:{}", r.root);
    r.write(move |tx| tx.execute("DELETE FROM meta WHERE key=?", [&key]));
    assert!(matches!(
        r.book.verdict(&p, &id, true, 5, end()),
        Err(Error::RolledBack)
    ));
    r.read(|tx| {
        assert!(
            news(tx, &c, true)?
                .end_marked_child_after_acceptance(tx, stamp, |_| Ok(true))
                .is_err()
        );
        Ok(())
    });
    assert!(matches!(
        r.book.mark_leaving(&p, &c, 3, end(), |_| Ok(true)),
        Err(Error::RolledBack)
    ));
    assert_news(&r, &c, false);
}

#[test]
fn lost_prelude_ticket_never_returns_a_later_mark_or_admits_a_retry() {
    let r = Rig::new();
    let (p, c) = r.register_agent("a", "child");
    let release = crate::settlement::sides::pause(&r, StoreKind::Main);
    let by = Instant::now() + Duration::from_millis(150);
    assert!(matches!(
        r.book.mark_leaving(&p, &c, 3, by, |_| Ok(true)),
        Err(Error::Ambiguous)
    ));
    assert!(r.read(|tx| c.leave_stamp(tx)).is_none());
    assert!(matches!(
        r.book.mark_leaving(&p, &c, 4, end(), |_| Ok(true)),
        Err(Error::Busy)
    ));
    r.book.revoke(&p).unwrap();
    release.send(()).unwrap();
    r.book.drain().unwrap();
    assert_eq!(r.read(|tx| c.leave_stamp(tx)).unwrap().at(), 3);
}

#[path = "departure.rs"]
mod departure;
