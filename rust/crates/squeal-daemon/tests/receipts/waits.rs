use super::*;
use squeal_daemon::receipts::{MAX_CONSUMERS, WaitKind};

#[test]
fn a_poll_step_owns_no_gate_or_reservation_and_cancellation_can_win_during_projection() {
    let (_tmp, _scratch, writers, route) = fixture();
    let book = Book::new(route, &writers);
    let a = book.enroll(consumer("a")).unwrap();
    let b = book.enroll(consumer("b")).unwrap();
    let end = deadline();
    let wait = book.wait(&a, WaitKind::Idle, end, 2).unwrap();
    let peer = book.wait(&b, WaitKind::Idle, end, 1).unwrap();
    assert!(matches!(book.cancel(&a, &peer), Err(Error::Stale)));
    assert!(matches!(book.poll(&b, &wait), Err(Error::Stale)));
    let mut poll = book.poll(&a, &wait).unwrap();
    poll.state += 1;
    assert!(matches!(book.poll(&a, &wait), Err(Error::Stale)));
    let next = book.defer(poll).unwrap();
    assert!(next != wait);
    assert!(matches!(book.cancel(&a, &wait), Err(Error::Stale)));
    assert!(matches!(book.poll(&a, &wait), Err(Error::Stale)));
    let cut = Barrier::new(2);
    thread::scope(|s| {
        s.spawn(|| {
            let poll = book.poll(&a, &next).unwrap();
            assert_eq!(poll.deadline(), end);
            assert_eq!(poll.state, 3);
            cut.wait();
            cut.wait();
            assert!(matches!(book.claim(poll, deadline()), Err(Error::Stale)));
        });
        cut.wait();
        let lease = book.reserve(&a, end).unwrap();
        book.release(lease).unwrap();
        book.cancel(&a, &next).unwrap();
        assert!(matches!(book.cancel(&a, &next), Err(Error::Stale)));
        cut.wait();
    });
    let poll = book.poll(&b, &peer).unwrap();
    let lease = book.claim(poll, deadline()).unwrap();
    let report = book.prepare(lease, "peer".to_owned()).unwrap();
    assert!(matches!(book.cancel(&b, &peer), Err(Error::Stale)));
    assert!(book.vote(&b, &report, true).unwrap().is_some());
    writers.close().unwrap();
}

#[test]
fn advancing_the_turn_invalidates_old_idle_even_after_return_to_idle() {
    let (_tmp, _scratch, writers, route) = fixture();
    let book = Book::new(route.clone(), &writers);
    let a = book.enroll(consumer("a")).unwrap();
    let wait = book.wait(&a, WaitKind::Idle, deadline(), 1).unwrap();
    let poll = book.poll(&a, &wait).unwrap();
    let lease = book.reserve(&a, deadline()).unwrap();
    let prompt = book.advance(&a).unwrap();
    let new_idle = book.advance(&prompt).unwrap();
    let fresh = book.wait(&new_idle, WaitKind::Idle, deadline(), 2).unwrap();
    assert!(matches!(book.defer(poll), Err(Error::Stale)));
    assert!(matches!(
        book.prepare(lease, "old".to_owned()),
        Err(Error::Stale)
    ));
    assert!(matches!(
        book.synchronize(&a, deadline(), |_| Ok(())),
        Err(Error::Stale)
    ));
    let current = book.resolve(&route, &consumer("a")).unwrap();
    assert!(matches!(book.poll(&current, &wait), Err(Error::Stale)));
    book.finish(book.poll(&current, &fresh).unwrap()).unwrap();
    assert!(matches!(book.poll(&current, &fresh), Err(Error::Stale)));
    writers.close().unwrap();
}

#[test]
fn waits_are_bounded_by_kind_and_capacity_not_by_foreground_lanes() {
    let (_tmp, _scratch, writers, route) = fixture();
    let book = Book::new(route, &writers);
    for i in 0..MAX_CONSUMERS {
        let pin = book.enroll(consumer(&i.to_string())).unwrap();
        for kind in [WaitKind::Idle, WaitKind::Fast, WaitKind::Slow] {
            let id = book.wait(&pin, kind, deadline(), 0).unwrap();
            assert!(matches!(
                book.wait(&pin, kind, deadline(), 0),
                Err(Error::Busy)
            ));
            let poll = book.poll(&pin, &id).unwrap();
            book.defer(poll).unwrap();
        }
        let lease = book.reserve(&pin, deadline()).unwrap();
        book.release(lease).unwrap();
    }
    assert!(matches!(
        book.enroll(consumer("overflow")),
        Err(Error::Busy)
    ));
    for kind in StoreKind::ALL {
        assert_eq!(writers.writer(kind).stats().submitted, 0);
    }
    writers.close().unwrap();
}

#[test]
fn expiration_leaves_news_owed_and_never_renews_a_poll_budget() {
    let (_tmp, _scratch, writers, route) = fixture();
    let book = Book::new(route, &writers);
    let a = book.enroll(consumer("a")).unwrap();
    let end = Instant::now() + Duration::from_millis(100);
    let id = book
        .prepare(book.reserve(&a, end).unwrap(), "unheard".to_owned())
        .unwrap();
    let wait = book.wait(&a, WaitKind::Idle, end, 0).unwrap();
    let poll = book.poll(&a, &wait).unwrap();
    let next = book.defer(poll).unwrap();
    thread::sleep(end.saturating_duration_since(Instant::now()));
    assert!(matches!(book.vote(&a, &id, true), Err(Error::Expired)));
    assert!(matches!(book.poll(&a, &next), Err(Error::Expired)));
    let new = book.reserve(&a, deadline()).unwrap();
    assert!(matches!(book.vote(&a, &id, false), Err(Error::Stale)));
    book.release(new).unwrap();
    book.wait(&a, WaitKind::Idle, deadline(), 0).unwrap();
    for kind in StoreKind::ALL {
        assert_eq!(writers.writer(kind).stats().submitted, 0);
    }
    writers.close().unwrap();
}

#[test]
fn the_remaining_idle_budget_cannot_extend_a_short_report_deadline() {
    let (_tmp, _scratch, writers, route) = fixture();
    let book = Book::new(route, &writers);
    let a = book.enroll(consumer("a")).unwrap();
    let wait = book.wait(&a, WaitKind::Idle, deadline(), 0).unwrap();
    let poll = book.poll(&a, &wait).unwrap();
    assert!(matches!(
        book.claim(poll, Instant::now()),
        Err(Error::Expired)
    ));
    assert!(matches!(book.poll(&a, &wait), Err(Error::Stale)));
    book.reserve(&a, deadline()).unwrap();
    writers.close().unwrap();
}
