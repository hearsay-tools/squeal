use super::*;
use crate::socket::native::{Operation, Route};

#[test]
fn ready_resumes_the_recorded_turn_without_another_write_or_a_new_clock() {
    for (engine, other) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut c = required(Harness::Codex);
        let (mut hook, stamp) = observations::peer(&c);
        let Action::Prepare(p) = &mut hook.action else {
            unreachable!()
        };
        // A new clock would park for three seconds awaiting End. The
        // original handoff window has already closed, so finish now.
        p.started_ms -= 4000;
        // A valid stamp and policy without RecordWait are insufficient.
        let before = c.f.service.writers[0].stats().submitted;
        let policy = history(&c, &hook, |ctx| {
            Ok(ctx.slow_seed(&hook, Clock::slow(&hook)?)?.policy)
        })
        .unwrap();
        let missing = Operation::ResumeSlow {
            expected: stamp,
            resume: crate::socket::native::SlowResume {
                policy: squeal_keys::digest::hex(&policy),
                handoff: None,
                since_ms: None,
                clean_head: None,
            },
        };
        assert!(matches!(
            native_hook(&c.f, &hook, missing),
            Err(Refusal::Conflict)
        ));
        assert_eq!(c.f.service.writers[0].stats().submitted, before);
        let (expected, resume) = record_at(&c, &hook).resume_inputs().unwrap();
        if engine {
            c.id = c.f.register();
        }
        let before = c.f.service.writers[0].stats().submitted;
        let settings = if other {
            elsewhere(&c.f)
        } else {
            c.f.settings.clone()
        };
        let send = |expected| {
            native_from(
                &c.f,
                &settings,
                &hook,
                Operation::ResumeSlow {
                    expected,
                    resume: resume.clone(),
                },
            )
        };
        let mut stale = expected.clone();
        stale.turn += 1;
        assert!(matches!(send(stale), Err(Refusal::Conflict)));
        let (route, reply) = send(expected).unwrap();
        if engine {
            assert!(route == Route::Engine(c.id.clone()));
        } else {
            assert!(matches!(route, Route::History(_)));
        }
        silent(reply);
        // A live engine has independent background journal writes.
        if !engine {
            assert_eq!(c.f.service.writers[0].stats().submitted, before);
        }
        assert_eq!(Step::slow_calls(), (0, 0));
    }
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

#[test]
#[ignore = "requires paired Node executables"]
fn ready_can_bind_after_a_private_git_probe_before_the_group_clock_starts() {
    let mut c = live(Harness::ClaudeCode, 0, RED);
    c.handoff(hooks::now().unwrap());
    let (hook, _) = observations::peer(&c);
    let state = record_at(&c, &hook);
    let SlowStep::Tree(probe, _) = poll(&c, &hook, state).unwrap() else {
        panic!("expected Git outside ownership")
    };
    let (expected, resume) = probe.complete(None).unwrap().resume_inputs().unwrap();
    assert!(resume.handoff.is_some() && resume.since_ms.is_none());
    c.id = c.f.register();
    let (route, reply) =
        native_hook(&c.f, &hook, Operation::ResumeSlow { expected, resume }).unwrap();
    assert!(route == Route::Engine(c.id.clone()));
    assert!(matches!(
        reply,
        Reply::Answer {
            answer: Answer::Block(_),
            ..
        }
    ));
    assert_eq!(c.state().0.holds, 1);
}
