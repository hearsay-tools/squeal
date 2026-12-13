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
