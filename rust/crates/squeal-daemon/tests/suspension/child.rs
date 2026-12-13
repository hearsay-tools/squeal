use super::*;
use squeal_daemon::{
    consumers::LeaveStamp, lifecycle::Offline, receipts::PrivateError, settlement::Action,
    socket::Refusal,
};

fn held(f: &Fixture, c: &consumers::Pin, block: bool) -> (Suspended<()>, ReportId, LeaveStamp) {
    let private = Private::open(&f.scratch, &f.root, end()).unwrap();
    let book = private.book();
    let pin = book
        .enroll(Hook {
            harness: Harness::ClaudeCode,
            session: "s".into(),
            agent: "child".into(),
            action: c.generation().clone(),
        })
        .unwrap();
    let (pin, stamp) = book.mark_leaving(&pin, c, 2, end(), |_| Ok(true)).unwrap();
    let lease = book.reserve(&pin, end()).unwrap();
    let bundle = snapshot(&f.scratch, StoreKind::Main, |tx| {
        let clear = c.read(tx, Slot::RegistrationOwed)?.clear();
        let b = Bundle::new(c)
            .registration(clear, |_, _| Ok(()))
            .unwrap()
            .heard_at_stop(tx, true)?;
        if block {
            b.clear_marked_at_stop(tx, stamp, |_| Ok(true))
        } else {
            b.end_marked_child_after_acceptance(tx, stamp, |_| Ok(true))
        }
    })
    .unwrap();
    let id = book.offer(lease, bundle).unwrap();
    (private.suspend(pin, id.clone()).unwrap(), id, stamp)
}

#[test]
fn departure_sees_the_advanced_pin_and_exact_stamp_before_exclusivity_ends() {
    let f = Fixture::new();
    let c = f.register("child");
    let (b, id, stamp) = held(&f, &c, false);
    let result = b
        .verdict(&id, true, 3, end(), |owner, book, (pin, leave), by| {
            assert_eq!(
                ServerGuard::acquire(&f.scratch).unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
            assert!(!f.owed(&c));
            assert!(leave == stamp);
            assert_eq!(pin.turn(), 1);
            book.revoke(pin).unwrap();
            book.drain().unwrap();
            owner.end_marked_child(
                &f.root,
                (&c, &leave),
                Harness::ClaudeCode,
                3,
                &mut Offline,
                by,
            )
        })
        .unwrap()
        .unwrap();
    assert!(result.end_child && result.leave == Some(stamp));
    assert!(!snapshot(&f.scratch, StoreKind::Main, |tx| c.current(tx)).unwrap());
    drop(ServerGuard::acquire(&f.scratch).unwrap());
}

#[test]
fn post_vote_resume_or_equal_ms_remark_prevents_removal_but_not_accepted_contact() {
    for race in [Action::Resume, Action::Leaving(Some(2))] {
        let f = Fixture::new();
        let c = f.register("child");
        let (b, id, stamp) = held(&f, &c, false);
        let result = b.verdict(&id, true, 3, end(), |owner, book, (pin, leave), by| {
            assert!(leave == stamp);
            let next = book.immediate(pin, &c, race, by, |_| Ok(true)).unwrap();
            assert_eq!(pin.turn(), next.turn());
            book.revoke(pin).unwrap();
            book.drain().unwrap();
            owner.end_marked_child(
                &f.root,
                (&c, &leave),
                Harness::ClaudeCode,
                3,
                &mut Offline,
                by,
            )
        });
        assert!(matches!(
            result,
            Err(PrivateError::Departure(Refusal::Conflict))
        ));
        assert!(!f.owed(&c));
        assert!(
            snapshot(&f.scratch, StoreKind::Main, |tx| Ok(
                c.current(tx)? && !stamp.current(tx, &c)?
            ))
            .unwrap()
        );
    }
}

#[test]
fn veto_preserves_child_and_news_and_accepted_block_clears_only_the_mark() {
    let f = Fixture::new();
    let c = f.register("child");
    for block in [false, true] {
        let (b, id, stamp) = held(&f, &c, block);
        assert!(
            b.verdict(&id, false, 3, end(), |_, _, _, _| unreachable!())
                .unwrap()
                .is_none()
        );
        assert!(f.owed(&c));
        assert!(snapshot(&f.scratch, StoreKind::Main, |tx| stamp.current(tx, &c)).unwrap());
    }
    let (b, id, _) = held(&f, &c, true);
    let result = b
        .verdict(&id, true, 3, end(), |_, _, _, _| unreachable!())
        .unwrap()
        .unwrap();
    assert!(!result.end_child && result.leave.is_none());
    assert!(!f.owed(&c));
    assert!(
        snapshot(&f.scratch, StoreKind::Main, |tx| c.leave_stamp(tx))
            .unwrap()
            .is_none()
    );
}
