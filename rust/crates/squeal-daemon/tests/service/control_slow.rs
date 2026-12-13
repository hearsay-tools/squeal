//! The Fast writer is already admitted but cannot finish until this call returns.
use super::*;

fn slow() -> Case {
    let mut case = Case::new();
    let Action::Prepare(p) = &mut case.hook.action else {
        unreachable!()
    };
    p.event = Event::StopSlow { guarded: false };
    case
}

fn park(ctx: &Live<'_>, step: Step<'_>) -> Result<Reply> {
    let required = stop::Required {
        tests: &["suite"],
        ..Default::default()
    };
    let slow =
        stop::Slow::begin(step.harness(), step.clock().started(), 0, 12000., &required).unwrap();
    step.pending(ctx, State::Slow(slow), 250)
}

fn pending(reply: Result<Reply>) -> WaitId {
    match reply {
        Ok(Reply::Pending { wait, .. }) => wait,
        Err(e) => panic!("lost Slow: {e:?}"),
        _ => panic!("expected a pending Slow wait"),
    }
}

fn handoff() -> Write {
    Write::End {
        idle: stop::Idle {
            handoff_ms: Some(123),
            ..Default::default()
        },
        at_revision: None,
    }
}

fn during<T>(case: &Case, ctx: &Live<'_>, action: Write, run: impl FnOnce() -> T) -> T {
    let (c, pin) = ctx.pins.as_ref().unwrap();
    let book = ctx.book;
    let release = case.f.stall();
    thread::scope(|scope| {
        let writing = scope.spawn(move || book.immediate(pin, c, action, end(), |_| Ok(true)));
        wait(|| matches!(book.quiescent(pin), Err(receipts::Error::Busy)));
        let result = run();
        release.send(()).unwrap();
        writing.join().unwrap().unwrap();
        result
    })
}

#[test]
fn first_park_during_fast_end_survives() {
    let case = slow();
    let id = pending(case.step(case.hook.action.clone(), |ctx, step| {
        during(&case, ctx, handoff(), || park(ctx, step))
    }));
    case.call(Action::Cancel(id), end()).unwrap();
}

#[test]
fn defer_during_fast_end_survives() {
    let case = slow();
    let first = pending(case.step(case.hook.action.clone(), |ctx, step| park(ctx, step)));
    let next = pending(case.step(Action::Poll(first.clone()), |ctx, step| {
        during(&case, ctx, handoff(), || step.defer(ctx, 250))
    }));
    assert!(next != first);
    case.call(Action::Cancel(next), end()).unwrap();
}

#[test]
fn cancel_during_write_prevents_checked_out_slow_from_returning() {
    let case = slow();
    let first = pending(case.step(case.hook.action.clone(), |ctx, step| park(ctx, step)));
    let cancelled = case.step(Action::Poll(first.clone()), |ctx, step| {
        during(&case, ctx, handoff(), || {
            case.call(Action::Cancel(first), end())?;
            step.defer(ctx, 250)
        })
    });
    assert!(matches!(cancelled, Err(Refusal::Conflict)));
    let fresh = pending(case.step(case.hook.action.clone(), |ctx, step| park(ctx, step)));
    case.call(Action::Cancel(fresh), end()).unwrap();
}
