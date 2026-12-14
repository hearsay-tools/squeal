//! Exercise continuation control, not Slow's observation or policy decisions.
//! Record first, then bar a real submission behind a stalled Main writer.
use super::*;
use receipts::{Error, WaitKind};

fn slow() -> Case {
    let mut case = Case::new();
    let Action::Prepare(p) = &mut case.hook.action else {
        unreachable!()
    };
    p.event = Event::StopSlow { guarded: false };
    case.step(case.hook.action.clone(), |ctx, _| {
        assert_eq!(
            immediate(ctx, Write::RecordWait, |_| Ok(true))?,
            Applied::Done
        );
        Ok(Miss)
    })
    .unwrap();
    case
}

fn issue(case: &Case) -> WaitId {
    pending(case.step(case.hook.action.clone(), |ctx, step| park(ctx, step)))
}

fn park(ctx: &Live<'_>, step: Step<'_>) -> Result<Reply> {
    let required = stop::Required {
        tests: &["suite"],
        ..Default::default()
    };
    let turn = ctx.pins.as_ref().unwrap().1.turn();
    let slow = stop::Slow::begin(
        step.entry().harness,
        step.entry().clock.started(),
        turn,
        12_000.,
        &required,
    )
    .unwrap();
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
        wait(|| {
            matches!(book.quiescent(pin), Err(Error::Busy))
                && case.f.service.writers[0].stats().depth > 0
        });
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
    let first = issue(&case);
    let next = pending(case.step(Action::Poll(first.clone()), |ctx, step| {
        during(&case, ctx, handoff(), || step.defer(ctx, 250))
    }));
    assert!(next != first);
    case.call(Action::Cancel(next), end()).unwrap();
}

#[test]
fn cancel_during_write_prevents_checked_out_slow_from_returning() {
    let case = slow();
    let first = issue(&case);
    let cancelled = case.step(Action::Poll(first.clone()), |ctx, step| {
        during(&case, ctx, handoff(), || {
            // A second Poll cannot rotate the ID out from under a checkout.
            assert!(matches!(
                case.call(Action::Poll(first.clone()), end()),
                Err(Refusal::Conflict)
            ));
            case.call(Action::Cancel(first), end())?;
            step.defer(ctx, 250)
        })
    });
    assert!(matches!(cancelled, Err(Refusal::Conflict)));
    let fresh = issue(&case);
    case.call(Action::Cancel(fresh), end()).unwrap();
}

#[test]
fn poll_during_fast_end_rotates_without_projection_then_one_takeover() {
    let case = slow();
    let mut by = None;
    let parked = pending(case.step(case.hook.action.clone(), |ctx, mut step| {
        step.cache_head(Some("prior".into()))?;
        let clock = step.entry().clock;
        by = Some(clock.by(clock.started() + 3_600_000));
        park(ctx, step)
    }));
    let next = pending(case.step(case.hook.action.clone(), |ctx, _| {
        during(&case, ctx, handoff(), || {
            case.call(Action::Poll(parked.clone()), end())
        })
    }));
    assert!(next != parked);
    assert!(matches!(
        case.call(Action::Cancel(parked), end()),
        Err(Refusal::Conflict)
    ));
    let last = pending(case.step(case.hook.action.clone(), |ctx, _| {
        let (_, pin) = ctx.pins.as_ref().unwrap();
        let poll = ctx.book.poll(pin, &next).unwrap();
        assert_eq!(by, Some(poll.deadline()));
        let wait = ctx.book.defer(poll).unwrap();
        Ok(Reply::Pending {
            wait,
            retry_ms: 250,
        })
    }));
    case.step(Action::Poll(last.clone()), |ctx, mut step| {
        assert_eq!(step.clean_head(), Some(Some("prior")));
        assert!(matches!(step.state_mut(), Some(State::Slow(_))));
        step.finish(ctx)?;
        let take = Write::TakeHold {
            holds: 0,
            handoff_ms: 123,
            revision: 0,
        };
        assert_eq!(immediate(ctx, take, |_| Ok(true))?, Applied::Done);
        Ok(Miss)
    })
    .unwrap();
    for stale in [next, last] {
        assert!(matches!(
            case.call(Action::Poll(stale), end()),
            Err(Refusal::Conflict)
        ));
        assert!(matches!(
            case.call(case.hook.action.clone(), end()),
            Ok(Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            })
        ));
        case.step(case.hook.action.clone(), |ctx, _| {
            let (c, pin) = ctx.pins.as_ref().unwrap();
            let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| c.turn(tx)).unwrap();
            assert!(pin.turn() == 1 && turn.idle.is_none() && turn.holds == 1);
            Ok(Miss)
        })
        .unwrap();
    }
}

#[test]
fn only_parked_slow_rotates_and_cancellation_can_remove_the_successor() {
    let case = slow();
    let first = issue(&case);
    case.step(case.hook.action.clone(), |ctx, _| {
        let (_, pin) = ctx.pins.as_ref().unwrap();
        let idle = ctx.book.wait(pin, WaitKind::Idle, end(), None).unwrap();
        let fast = ctx.book.wait(pin, WaitKind::Fast, end(), None).unwrap();
        during(&case, ctx, handoff(), || {
            for id in [&idle, &fast] {
                assert!(matches!(
                    case.call(Action::Poll(id.clone()), end()),
                    Err(Refusal::Busy)
                ));
                ctx.book.cancel(pin, id).unwrap();
            }
            for kind in [WaitKind::Fast, WaitKind::Idle, WaitKind::Slow] {
                assert!(matches!(
                    ctx.book.wait(pin, kind, end(), None),
                    Err(Error::Busy)
                ));
            }
            let next = pending(case.call(Action::Poll(first.clone()), end()));
            assert!(matches!(
                case.call(Action::Poll(first), end()),
                Err(Refusal::Conflict)
            ));
            assert!(matches!(ctx.book.poll(pin, &next), Err(Error::Busy)));
            case.call(Action::Cancel(next.clone()), end())?;
            assert!(matches!(
                case.call(Action::Poll(next), end()),
                Err(Refusal::Conflict)
            ));
            assert!(matches!(ctx.book.reserve(pin, end()), Err(Error::Busy)));
            Ok(Miss)
        })
    })
    .unwrap();
}

#[test]
fn a_prompt_advance_discards_even_a_rotated_token() {
    let case = slow();
    let first = issue(&case);
    let mut rotated = None;
    let result = case.step(case.hook.action.clone(), |ctx, _| {
        during(&case, ctx, Write::Prompt, || {
            rotated = Some(pending(case.call(Action::Poll(first), end())));
            Ok(Miss)
        })
    });
    assert!(matches!(result, Err(Refusal::Conflict)));
    assert!(matches!(
        case.call(Action::Poll(rotated.unwrap()), end()),
        Err(Refusal::Conflict)
    ));
    case.call(Action::Cancel(issue(&case)), end()).unwrap();
}

#[test]
fn ambiguous_write_never_allows_checkout_even_after_drain() {
    let case = slow();
    let first = issue(&case);
    let result = case.step(case.hook.action.clone(), |ctx, _| {
        let (c, pin) = ctx.pins.as_ref().unwrap();
        let book = ctx.book;
        let release = case.f.stall();
        let by = Instant::now() + Duration::from_millis(150);
        assert!(matches!(
            book.immediate(pin, c, handoff(), by, |_| Ok(true)),
            Err(settlement::Error::Ambiguous)
        ));
        release.send(()).unwrap();
        book.drain().unwrap();
        let next = pending(case.call(Action::Poll(first), end()));
        assert!(matches!(book.poll(pin, &next), Err(Error::Busy)));
        assert!(matches!(book.reserve(pin, end()), Err(Error::Busy)));
        book.revoke(pin).unwrap();
        book.drain().unwrap();
        assert!(matches!(
            book.defer_parked_slow(pin, &next),
            Err(Error::Stale)
        ));
        Ok(Miss)
    });
    assert!(matches!(result, Err(Refusal::Conflict)));
}

#[test]
fn expired_token_cannot_rotate_while_writing() {
    let case = slow();
    case.step(case.hook.action.clone(), |ctx, _| {
        let (_, pin) = ctx.pins.as_ref().unwrap();
        during(&case, ctx, handoff(), || {
            let by = Instant::now() + Duration::from_millis(100);
            let id = ctx.book.wait(pin, WaitKind::Slow, by, None).unwrap();
            thread::sleep(by.saturating_duration_since(Instant::now()));
            assert!(matches!(
                ctx.book.defer_parked_slow(pin, &id),
                Err(Error::Expired)
            ));
            assert!(matches!(
                case.call(Action::Poll(id), end()),
                Err(Refusal::Unavailable)
            ));
            Ok(Miss)
        })
    })
    .unwrap();
}

#[path = "pin_entry.rs"]
mod pin_entry;
