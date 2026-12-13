use super::*;
use crate::observer_proof::{Challenges, Frozen, Window};
use squeal_keys::digest::sha256;

#[test]
#[ignore = "requires paired Node executables"]
fn outage_spends_name_and_arrival_keeps_the_same_budget() {
    for peer in [false, true] {
        arrival(peer);
    }
}

fn arrival(peer: bool) {
    let mut c = live(Harness::ClaudeCode, 1500, RED);
    c.f.service
        .unregister(&c.f.settings.root, &c.id, end())
        .unwrap();
    let mut hook = c.hook();
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.generation = None;
    let clock = observer_time::Entry::capture()
        .unwrap()
        .start(p.started_ms)
        .unwrap();
    let old_turn = history(&c, &hook, |ctx| {
        assert_eq!(immediate(ctx, Write::Prompt, |_| Ok(true))?, Applied::Done);
        assert_eq!(
            immediate(
                ctx,
                Write::End {
                    idle: Idle {
                        handoff_ms: Some(hooks::now()? as u64),
                        ..Idle::default()
                    },
                    at_revision: None,
                },
                |_| Ok(true)
            )?,
            Applied::Done
        );
        Ok(ctx.pins.as_ref().unwrap().1.turn())
    })
    .unwrap();
    let observer = record_at(&c, &hook, &clock);
    Step::before_slow_check(|s| {
        let facts = s.facts.as_ref().unwrap();
        assert!(!facts.view(None).endpoint && !facts.fresh && facts.recorded.is_some());
        assert_eq!(facts.required().open_tests, &["suite"]);
        assert_eq!(facts.view(None).daemon, squeal_hooks::stop::Daemon::Down);
    });
    let SlowStep::Delay(observer, delay) = past_git(&c, &hook, observer) else {
        panic!("expected a local delay")
    };
    assert!(delay <= Duration::from_millis(250));
    let (machine, bytes) = observer.retention();
    assert!(bytes >= 33);
    let progress = machine.clone().into_progress().unwrap();
    let squeal_hooks::stop::SlowPhase::Groups {
        since_ms,
        down_since_ms,
        ref asked,
        ..
    } = progress.phase
    else {
        panic!("lost groups")
    };
    assert_eq!(asked, &["suite"]);
    assert_eq!(down_since_ms, Some(since_ms));
    let by = clock.anchor + Duration::from_millis(since_ms - clock.evidence.epoch_ms + 1500);
    let original = history(&c, &hook, |ctx| {
        let (consumer, _) = ctx.pins.as_ref().unwrap();
        let turn =
            writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx)).unwrap();
        crate::observer_data::Original::new(
            ctx.scratch.clone_id(),
            ctx.settings,
            &hook,
            &squeal_policy::load_policy(ctx.env.root()),
            &turn,
            clock.evidence,
        )
        .ok_or(Refusal::Invalid)
    })
    .unwrap();
    let window = Window::new(Instant::now(), clock.deadline).unwrap();
    let bytes = observer.freeze(&original, clock).unwrap();
    let server = "00000000000000000000000000000000";
    let challenges = Challenges::new(server).unwrap();
    let secret = [23; 32];
    let frozen = Frozen::new(original.binding(), server, &bytes, secret, window).unwrap();
    let echo = challenges
        .open(
            original.binding(),
            frozen.opening(),
            sha256(&[&secret]),
            window,
        )
        .unwrap();
    let auth = original
        .finish(&challenges, server, frozen.answer(server, echo).unwrap())
        .unwrap();
    let mut auth = Some(auth);
    let state = peer.then(|| {
        history(&c, &hook, |ctx| {
            let state = ctx.restore_slow(&hook, &original, auth.take().unwrap())?;
            let SlowStep::Delay(state, _) =
                ctx.history_slow(&hook, state, || panic!("unexpected terminal"), None)?
            else {
                panic!("not waiting after restore")
            };
            Ok(state)
        })
        .unwrap()
    });
    // Arrival is still inside the budget, but a reset would give us extra time.
    thread::sleep(Duration::from_millis(100));
    c.id = c.f.register();
    let mut answer = None;
    c.event(|ctx| {
        assert_ne!(old_turn, ctx.pins.as_ref().unwrap().1.turn());
        let observer =
            state.unwrap_or_else(|| ctx.restore_slow(&hook, &original, auth.unwrap()).unwrap());
        assert!(observer.retention().0.clone().into_progress().is_none());
        answer = Some(ctx.resume_slow(&hook, observer, || true).unwrap());
    });
    let token = pending(answer.unwrap());
    assert_eq!(Step::slow_calls(), (0, 0));
    thread::sleep(by.saturating_duration_since(Instant::now()) + Duration::from_millis(2));
    let Reply::Answer {
        answer: Answer::Block(text),
        ..
    } = c.send(Action::Poll(token)).unwrap()
    else {
        panic!("lost original timeout")
    };
    assert!(text.as_str().unwrap().contains("after 1.5 s"));
    assert_eq!(Step::slow_calls(), (0, 0));
    assert_eq!(c.state().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn movement_discards_tentative_stamp_and_writer_rejects_late_replacement() {
    use std::rc::Rc;
    let c = Rc::new(live(Harness::ClaudeCode, 0, RED));
    let at = hooks::now().unwrap();
    c.handoff(at);
    let (hook, state) = start(&c);
    let replace = || {
        let c = c.clone();
        let hook = hook.clone();
        move || {
            history(&c, &hook, |ctx| {
                assert_eq!(
                    immediate(
                        ctx,
                        Write::End {
                            idle: Idle {
                                handoff_ms: Some(at as u64),
                                ..Idle::default()
                            },
                            at_revision: None,
                        },
                        |_| Ok(true)
                    )?,
                    Applied::Done
                );
                Ok(())
            })
            .unwrap()
        }
    };
    let early = replace();
    Step::before_slow_check(move |_| early());
    let SlowStep::Delay(state, delay) = poll(&c, &hook, state).unwrap() else {
        panic!("expected recheck")
    };
    assert_eq!(delay, Duration::from_millis(1));
    assert_eq!(state.retention().0.accepted_handoff(), None);
    let SlowStep::Tree(probe, _) = poll(&c, &hook, state).unwrap() else {
        panic!("expected Git")
    };
    Step::before_slow_effect(replace());
    assert!(matches!(
        poll(&c, &hook, probe.complete(None).unwrap()),
        Err(Refusal::Conflict)
    ));
    history(&c, &hook, |ctx| {
        let consumer = &ctx.pins.as_ref().unwrap().0;
        let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn(tx)).unwrap();
        assert!(turn.idle.is_some() && turn.holds == 0);
        Ok(())
    })
    .unwrap();
}
