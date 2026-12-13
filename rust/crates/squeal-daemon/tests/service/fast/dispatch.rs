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
    let mut h = main(false);
    let first = token(native_hook(&f, &h, admit(&f, &h)).unwrap());
    h.action = Action::Poll(first.clone());
    let next = token(native_hook(&f, &h, Operation::Observe).unwrap());
    assert!(first != next);
    assert_eq!(
        native_hook(&f, &h, Operation::Observe).err(),
        Some(Refusal::Conflict)
    );
    write(&f, "DELETE FROM test_file_keys");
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
    h.action = Action::Verdict {
        report,
        accepted: true,
    };
    let control = Operation::Control {
        epoch: epoch.clone(),
    };
    let (route, reply) = native_hook(&f, &h, control.clone()).unwrap();
    assert!(route == Route::History(epoch) && reply.matches_control(&h.action));
    assert!(native_hook(&f, &h, control).is_err());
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
    let mut h = event();
    peer(&f, &h, |ctx| leave(ctx, &h)).unwrap();
    let op = admit(&f, &h);
    let first = token(native_hook(&f, &h, op.clone()).unwrap());
    let other = token(native_hook(&f, &h, op).unwrap());
    f.register();
    h.action = Action::Poll(first);
    assert_eq!(
        native_hook(&f, &h, Operation::Observe).err(),
        Some(Refusal::Conflict)
    );
    h.action = Action::Cancel(other);
    let (route, reply) = native_hook(&f, &h, Operation::Observe).unwrap();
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
