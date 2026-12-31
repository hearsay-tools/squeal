use super::*;
use crate::socket::native::Route;
use squeal_hooks::WaitId;

fn admit(f: &Fixture, h: &Hook) -> Operation {
    Operation::Admit {
        engine: None,
        prior: prior(f, h),
    }
}

fn token((route, reply): (Route, Reply)) -> WaitId {
    let (Route::Unbound, Reply::Pending { wait, .. }) = (route, reply) else {
        panic!("expected unbound Fast")
    };
    wait
}

#[test]
fn registered_fast_rotates_then_offers_only_on_the_original_epoch() {
    let f = registered(&main(false));
    stopped(&f);
    write(&f, PENDING);
    let clock = EventClock::start();
    let mut h = main(false);
    let first = token(native_hook(&f, &h, admit(&f, &h)).unwrap());
    clock.advance(100);
    h.action = Action::Poll(first.clone());
    let next = token(native_hook(&f, &h, Operation::Observe).unwrap());
    clock.check(Some(1900), false);
    assert!(first != next);
    assert_eq!(
        native_hook(&f, &h, Operation::Observe).err(),
        Some(Refusal::Conflict)
    );
    clock.check(None, false); // spent ID, not an expired matching slot
    write(&f, "DELETE FROM main.test_file_keys");
    clock.advance(100);
    h.action = Action::Poll(next);
    let (
        Route::History(epoch),
        Reply::Answer {
            report: Some(report),
            answer: Answer::Block(_),
            ..
        },
    ) = native_hook(&f, &h, Operation::Observe).unwrap()
    else {
        panic!("expected stopped news")
    };
    clock.check(Some(1800), false);
    clock.advance(100);
    h.action = Action::Verdict {
        report,
        accepted: true,
    };
    let control = Operation::Control {
        epoch: epoch.clone(),
    };
    let (route, reply) = native_hook(&f, &h, control.clone()).unwrap();
    assert!(route == Route::History(epoch) && reply.matches_control(&h.action));
    assert_eq!(native_hook(&f, &h, control).err(), Some(Refusal::Conflict));
}

#[test]
fn marked_child_wait_cannot_follow_an_engine_but_can_cancel_after_arrival() {
    let event = || {
        stop(
            "child",
            Event::SubagentStop {
                fork: false,
                active: true,
            },
        )
    };
    let f = registered(&event());
    stopped(&f);
    write(&f, PENDING);
    let clock = EventClock::start();
    let mut h = event();
    peer(&f, &h, |ctx| leave(ctx, &h)).unwrap();
    let op = admit(&f, &h);
    let first = token(native_hook(&f, &h, op.clone()).unwrap());
    let other = token(native_hook(&f, &h, op).unwrap());
    f.register();
    clock.advance(100);
    h.action = Action::Poll(first);
    let refusal = native_hook(&f, &h, Operation::Observe).err();
    clock.check(Some(1900), true); // matched a live ID, then hit the engine
    assert_eq!(refusal, Some(Refusal::Conflict));
    clock.advance(100);
    h.action = Action::Cancel(other);
    let (route, reply) = native_hook(&f, &h, Operation::Observe).unwrap();
    clock.check(Some(1800), false);
    assert!(route == Route::Unbound && reply.matches_control(&h.action));
    assert!(turn(&f, &h).is_some());
}

#[test]
fn fork_cleanup_replies_on_history_without_a_leave() {
    let event = || {
        stop(
            "child",
            Event::SubagentStop {
                fork: true,
                active: false,
            },
        )
    };
    let f = registered(&event());
    let h = event();
    let (route, reply) = native_hook(&f, &h, admit(&f, &h)).unwrap();
    assert!(matches!(route, Route::History(_)));
    silent(reply);
    assert!(turn(&f, &h).is_none());
}

#[test]
fn expired_prepare_is_unavailable_without_admitting_a_wait() {
    let f = registered(&main(false));
    stopped(&f);
    write(&f, PENDING);
    let mut h = main(false);
    let Action::Prepare(p) = &mut h.action else {
        unreachable!()
    };
    p.started_ms -= 2000;
    assert_eq!(
        native_hook(&f, &h, admit(&f, &h)).err(),
        Some(Refusal::Unavailable)
    );
    assert!(turn(&f, &h).unwrap().idle.is_none());
}

#[test]
fn poll_and_cancel_reject_matching_ids_at_two_seconds() {
    let f = registered(&main(false));
    stopped(&f);
    write(&f, PENDING);
    let clock = EventClock::start();
    let mut h = main(false);
    let op = admit(&f, &h);
    let issue = || token(native_hook(&f, &h, op.clone()).unwrap());
    let (live, poll, cancel) = (issue(), issue(), issue());
    clock.advance(1999);
    h.action = Action::Cancel(live);
    let (route, reply) = native_hook(&f, &h, Operation::Observe).unwrap();
    clock.check(Some(1), false);
    assert!(route == Route::Unbound && reply.matches_control(&h.action));
    clock.advance(1);
    for action in [Action::Poll(poll), Action::Cancel(cancel)] {
        h.action = action;
        let refusal = native_hook(&f, &h, Operation::Observe).err();
        clock.check(Some(0), false);
        assert_eq!(refusal, Some(Refusal::Conflict));
    }
    assert!(turn(&f, &h).unwrap().idle.is_none());
}

#[test]
fn pending_grace_ends_at_1500_ms_before_the_event_expires() {
    let f = registered(&main(false));
    stopped(&f);
    write(&f, PENDING);
    let clock = EventClock::start();
    let mut h = main(false);
    let first = token(native_hook(&f, &h, admit(&f, &h)).unwrap());
    clock.advance(1499);
    h.action = Action::Poll(first);
    let (Route::Unbound, Reply::Pending { wait, retry_ms }) =
        native_hook(&f, &h, Operation::Observe).unwrap()
    else {
        panic!("expected one last pending poll");
    };
    clock.check(Some(501), false);
    assert_eq!(retry_ms, 1);
    clock.advance(1);
    h.action = Action::Poll(wait);
    let (route, reply) = native_hook(&f, &h, Operation::Observe).unwrap();
    clock.check(Some(500), false);
    // Pending work still exists. Grace expiry refuses another delay, not the event.
    assert!(matches!(route, Route::History(_)));
    assert!(
        matches!(
            reply,
            Reply::Answer {
                report: Some(_),
                answer: Answer::Block(_),
                ..
            }
        ),
        "{:?}",
        reply.encode()
    );
}
