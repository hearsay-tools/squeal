use super::*;

#[test]
fn poll_preserves_handed_process_clock_and_negative_head_across_rotation() {
    let mut case = Case::new();
    let mut pi = prepare("main", None);
    pi.harness = Harness::Pi;
    pi.session = "pi".into();
    let mut generation = None;
    case.f
        .service
        .event(&case.f.settings.root, &case.id, &pi, end(), |ctx, h| {
            in_turn(ctx, h, || {})?;
            generation = Some(ctx.pins.as_ref().unwrap().0.generation().clone());
            Ok(Miss)
        })
        .unwrap();
    let Action::Prepare(mut p) = case.hook.action.clone() else {
        unreachable!()
    };
    p.generation = generation;
    pi.action = Action::PrepareHanded(p.clone());
    case.hook = pi;
    let first = case.issue();
    let mut by = None;
    let next = case
        .step(Action::Poll(first.clone()), |ctx, mut step| {
            assert!(step.entry().handed && step.prepare() == &*p);
            assert_eq!(step.clean_head(), Some(None));
            assert_eq!(
                step.cache_head(Some("other".into())),
                Err(Refusal::Conflict)
            );
            assert!(matches!(step.state_mut(), Some(State::Idle(_))));
            assert_eq!(
                ctx.deadline,
                step.entry().clock.by(p.started_ms as u64 + 5000)
            );
            by = Some(ctx.deadline);
            // Waiting has no delivery reservation.
            reserve(ctx)?.abandon();
            step.defer(ctx, 10)
        })
        .unwrap();
    let Reply::Pending { wait, .. } = next else {
        panic!("expected rotation")
    };
    assert!(first != wait);
    assert!(matches!(
        case.call(Action::Cancel(first), end()),
        Err(Refusal::Conflict)
    ));
    let next = case
        .step(Action::Poll(wait.clone()), |ctx, mut step| {
            assert_eq!(Some(ctx.deadline), by);
            step.win(ctx)?;
            assert!(matches!(
                case.call(Action::Cancel(wait), end()),
                Err(Refusal::Conflict)
            ));
            assert_eq!(
                immediate(ctx, Write::Seen(101), |_| Ok(true))?,
                Applied::Done
            );
            step.defer(ctx, 10)
        })
        .unwrap();
    let Reply::Pending { wait, .. } = next else {
        panic!("expected rearm")
    };
    case.step(Action::Poll(wait), |ctx, step| {
        assert_eq!(Some(ctx.deadline), by);
        step.finish(ctx)?;
        Ok(Miss)
    })
    .unwrap();
}

#[test]
fn cancel_during_projection_wins_against_claim_and_win_and_errors_free_the_slot() {
    let case = Case::new();
    for claim in [false, true] {
        let id = case.issue();
        case.step(Action::Poll(id.clone()), |ctx, mut step| {
            let cancel = Action::Cancel(id);
            assert!(case.call(cancel.clone(), end())?.matches_control(&cancel));
            if claim {
                assert!(matches!(step.claim(ctx), Err(Refusal::Conflict)));
            }
            assert_eq!(step.win(ctx), Err(Refusal::Conflict));
            reserve(ctx)?.abandon();
            Ok(Miss)
        })
        .unwrap();
    }
    let id = case.issue();
    assert!(matches!(
        case.step(Action::Poll(id), |ctx, step| step.defer(ctx, 0)),
        Err(Refusal::Invalid)
    ));
    let id = case.issue();
    assert!(matches!(
        case.step(Action::Poll(id), |_, _| Err(Refusal::Failed)),
        Err(Refusal::Failed)
    ));
    let id = case.issue();
    case.call(Action::Cancel(id), end()).unwrap();
}

#[test]
fn prompt_and_retirement_invalidate_checked_out_polls() {
    let case = Case::new();
    let id = case.issue();
    let stale = case.step(Action::Poll(id.clone()), |ctx, mut step| {
        // A separate prompt won. Neither the old wait nor a late claim can cross it.
        case.step(case.hook.action.clone(), |other, _| {
            assert_eq!(
                immediate(other, Write::Prompt, |_| Ok(true))?,
                Applied::Done
            );
            assert_eq!(other.pins.as_ref().unwrap().1.turn(), 1);
            Ok(Miss)
        })?;
        assert!(matches!(step.claim(ctx), Err(Refusal::Conflict)));
        Ok(Miss)
    });
    assert!(matches!(stale, Err(Refusal::Conflict)));
    assert!(matches!(
        case.call(Action::Cancel(id), end()),
        Err(Refusal::Conflict)
    ));
    let id = case.issue();
    let stopped = case.step(Action::Poll(id), |ctx, mut step| {
        case.f
            .service
            .unregister(&case.f.settings.root, &case.id, end())?;
        assert!(step.claim(ctx).is_err());
        Ok(Miss)
    });
    assert!(matches!(stopped, Err(Refusal::NotRegistered)));
}

#[test]
fn expired_claude_wait_can_touch_but_cannot_claim_a_wake() {
    let case = Case::new();
    let Action::Prepare(mut p) = case.hook.action.clone() else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap() - 5_001;
    case.step(Action::Prepare(p), |ctx, mut step| {
        let clock = step.entry().clock;
        let mut idle = stop::IdleWait::new(clock.started(), 5000, Some(0));
        assert_eq!(
            idle.poll(
                clock.now(),
                Some(&stop::View::default()),
                &stop::Idle::default(),
                &stop::Files::default(),
                &[]
            ),
            stop::IdleAction::TouchSeen
        );
        assert!(matches!(step.claim(ctx), Err(Refusal::Unavailable)));
        step.finish(ctx)?;
        assert_eq!(
            immediate(ctx, Write::Seen(123), |_| Ok(true))?,
            Applied::Done
        );
        Ok(Miss)
    })
    .unwrap();
}

#[test]
fn fast_parks_alongside_slow_record_and_no_request_set_is_truncated() {
    let case = Case::new();
    let Action::Prepare(mut p) = case.hook.action.clone() else {
        unreachable!()
    };
    p.event = Event::Stop {
        active: false,
        guarded: false,
    };
    let mut by = None;
    let fast = case
        .step(Action::Prepare(p.clone()), |ctx, mut step| {
            let stop::Entry::Fast(fast) = stop::enter(
                step.entry().harness,
                &step.prepare().event,
                true,
                0,
                step.entry().clock.started(),
                1500.,
            ) else {
                panic!("expected Fast")
            };
            assert_eq!(ctx.deadline, step.entry().clock.by(fast.deadline()));
            by = Some(ctx.deadline);
            step.cache_head(Some("a".repeat(40)))?;
            step.pending(
                ctx,
                State::Fast(hooks::drive::FastState {
                    machine: fast,
                    leaving_at: None,
                    absence: None,
                }),
                100,
            )
        })
        .unwrap();
    p.event = Event::StopSlow { guarded: false };
    let slow = case
        .step(Action::Prepare(p), |ctx, step| {
            let required = stop::Required {
                tests: &["slow"],
                ..Default::default()
            };
            let slow = stop::Slow::begin(
                step.entry().harness,
                step.entry().clock.started(),
                0,
                1e6,
                &required,
            )
            .unwrap();
            assert_eq!(
                immediate(ctx, Write::RecordWait, |_| Ok(true))?,
                Applied::Done
            );
            step.pending(ctx, State::Slow(slow), 250)
        })
        .unwrap();
    let (Reply::Pending { wait: f, .. }, Reply::Pending { wait: s, .. }) = (fast, slow) else {
        panic!("expected both waits")
    };
    case.step(Action::Poll(f), |ctx, mut step| {
        assert_eq!(Some(ctx.deadline), by);
        assert_eq!(step.clean_head().flatten(), Some("a".repeat(40).as_str()));
        assert!(matches!(step.state_mut(), Some(State::Fast(_))));
        let c = &ctx.pins.as_ref().unwrap().0;
        assert!(
            writer::snapshot(ctx.scratch, StoreKind::Main, |tx| Ok(c
                .read(tx, Slot::StopWait)?
                .waits(Harness::ClaudeCode)))
            .unwrap()
        );
        step.finish(ctx)?;
        Ok(Miss)
    })
    .unwrap();
    let oversized = case.step(Action::Poll(s.clone()), |ctx, mut step| {
        let now = step.entry().clock.now();
        let Some(State::Slow(slow)) = step.state_mut() else {
            panic!("expected Slow")
        };
        let name = "g".repeat(256 * 1024 + 1);
        let groups = [name.as_str()];
        let required = stop::Required {
            tests: &groups,
            open_tests: &groups,
            ..Default::default()
        };
        let view = stop::View {
            idle: true,
            handoff_ms: Some(now),
            endpoint: true,
            ..Default::default()
        };
        assert!(matches!(
            slow.poll(now, &view, &required),
            stop::SlowAction::Request { .. }
        ));
        step.defer(ctx, 250)
    });
    assert!(matches!(oversized, Err(Refusal::TooLarge)));
    assert!(matches!(
        case.call(Action::Cancel(s), end()),
        Err(Refusal::Conflict)
    ));
}
