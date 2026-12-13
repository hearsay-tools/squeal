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

fn overlap<A: Send, B: Send>(a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B + Send) -> (A, B) {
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
        assert!(!second.is_finished());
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
            overlap(preflight, checkout)
        } else {
            let (next, fast_result) = overlap(checkout, preflight);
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
