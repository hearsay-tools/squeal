//! The first requester has lifecycle exclusion but has not opened its SQL read.
//! Release only after the competitor reaches the wait.
use super::*;
use crate::{
    lifecycle::{PIN_ENTER, PIN_WAIT},
    socket::native::{Operation, Reply as Native},
};

fn fast(case: &Case) -> Result<()> {
    let mut hook = prepare("main", None);
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    p.event = Event::Stop {
        active: false,
        guarded: false,
    };
    let op = Operation::EnginePreflight(case.id.clone());
    let answer = case.f.service.native(&case.f.settings, &op, &hook, end())?;
    assert!(matches!(
        Native::decode(&op, &hook, &answer)?,
        Native::Prelude {
            eligible: false,
            stamp: Some(_)
        }
    ));
    Ok(())
}

fn poll(case: &Case, first: WaitId) -> Result<WaitId> {
    let reply = case.step(Action::Poll(first.clone()), |ctx, step| {
        step.defer(ctx, 250)
    })?;
    let next = pending(Ok(reply));
    assert!(next != first);
    Ok(next)
}

fn overlap<A: Send, B: Send>(
    a: impl FnOnce() -> A + Send,
    b: impl FnOnce() -> B + Send,
    while_waiting: impl FnOnce(),
) -> (A, B) {
    let (release, paused) = mpsc::channel();
    let (entered, ready) = mpsc::channel();
    let (waiting, notice) = mpsc::channel();
    thread::scope(|scope| {
        let first = scope.spawn(move || {
            PIN_ENTER.set(Some(Box::new(move || {
                entered.send(()).unwrap();
                paused.recv_timeout(Duration::from_secs(5)).unwrap();
            })));
            a()
        });
        ready.recv_timeout(Duration::from_secs(3)).unwrap();
        let second = scope.spawn(move || {
            PIN_WAIT.set(Some(waiting));
            b()
        });
        notice.recv_timeout(Duration::from_secs(3)).unwrap();
        while_waiting();
        release.send(()).unwrap();
        (first.join().unwrap(), second.join().unwrap())
    })
}

#[test]
fn preflight_and_first_slow_poll_take_turns() {
    for fast_first in [true, false] {
        let case = slow();
        let first = issue(&case);
        let preflight = || fast(&case);
        let checkout = || poll(&case, first.clone());
        let (fast_result, next) = if fast_first {
            overlap(preflight, checkout, || {})
        } else {
            let (next, fast_result) = overlap(checkout, preflight, || {});
            (fast_result, next)
        };
        fast_result.unwrap();
        let next = next.unwrap();
        assert!(matches!(
            case.call(Action::Poll(first), end()),
            Err(Refusal::Conflict)
        ));
        case.call(Action::Cancel(next), end()).unwrap();
    }
}

#[test]
fn cancel_behind_preflight_can_still_beat_a_checked_out_poll() {
    let case = slow();
    let token = issue(&case);
    let result = case.step(Action::Poll(token.clone()), |ctx, step| {
        let action = Action::Cancel(token.clone());
        let (preflight, cancel) =
            overlap(|| fast(&case), || case.call(action.clone(), end()), || {});
        preflight?;
        assert!(cancel?.matches_control(&action));
        step.defer(ctx, 250)
    });
    assert!(matches!(result, Err(Refusal::Conflict)));
    assert!(matches!(
        case.call(Action::Poll(token), end()),
        Err(Refusal::Conflict)
    ));
}

#[test]
fn original_deadline_expires_before_checkout() {
    let case = slow();
    let token = issue(&case);
    let (timed_out, notice) = mpsc::channel();
    let (preflight, ()) = overlap(
        || fast(&case),
        || {
            PIN_ENTER.set(Some(Box::new(|| panic!("expired read admitted"))));
            let by = Instant::now() + Duration::from_millis(100);
            let reply = case.call(Action::Poll(token.clone()), by);
            assert!(matches!(reply, Err(Refusal::Unavailable)));
            assert!(Instant::now() >= by);
            timed_out.send(()).unwrap();
        },
        || notice.recv_timeout(Duration::from_secs(3)).unwrap(),
    );
    preflight.unwrap();
    // The failed caller cannot retry. Its wait was never checked out.
    case.call(Action::Cancel(token), end()).unwrap();
}

#[test]
fn replacement_during_entry_does_not_redirect_either_requester() {
    let case = slow();
    let first = issue(&case);
    let f = &case.f;
    let (preflight, checkout) = overlap(
        || fast(&case),
        || poll(&case, first),
        || {
            f.service
                .unregister(&f.settings.root, &case.id, end())
                .unwrap();
            assert_ne!(case.id, f.register());
        },
    );
    assert_eq!(preflight, Err(Refusal::Conflict));
    assert!(matches!(checkout, Err(Refusal::Conflict)));
}

#[test]
fn lifecycle_mutation_and_real_bind_conflicts_are_not_waitable() {
    let f = Fixture::new();
    let s = &f.service;
    let g = open(s, &f.settings);
    let id = f.register();
    let root = &f.settings.root;
    let hook = prepare("main", Some(g.clone()));
    let denied = || s.event(root, &id, &hook, end(), |_, _| panic!("not bound"));
    s.lifecycle
        .exclusive(end(), || {
            assert_eq!(denied(), Err(Refusal::Busy));
            Ok(())
        })
        .unwrap();
    // Another harness occupying this identity prevents enrollment. The
    // durable consumer is still Claude, so this is Busy inside the bind.
    let engine = s.registry.lock().unwrap().active(root, &id, end()).unwrap();
    let other = engine
        .book
        .enroll(Hook {
            harness: Harness::Codex,
            session: hook.session.clone(),
            agent: hook.agent.clone(),
            action: g,
        })
        .unwrap();
    assert_eq!(denied(), Err(Refusal::Busy));
    engine.book.current(&other).unwrap();
    engine.book.revoke(&other).unwrap();
    s.event(root, &id, &hook, end(), |_, _| Ok(Miss)).unwrap();
}
