use super::*;
use crate::{
    observer_time,
    service::{
        HistoryAccess, HistoryRequest,
        hooks::drive::{SlowObserver, SlowStep, Step},
    },
};

fn history<T>(
    c: &Case,
    hook: &Hook,
    run: impl FnOnce(&mut hooks::Call<'_>) -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    let mut result = None;
    HistoryAccess(&c.f.service).admit(
        &c.f.settings,
        hook,
        HistoryRequest::Prepare(None),
        end(),
        |h| {
            result = Some(run(h.call()?)?);
            Ok(squeal_json::object! {})
        },
    )?;
    Ok(result.unwrap())
}

fn start(c: &Case) -> (Hook, SlowObserver) {
    c.f.service
        .unregister(&c.f.settings.root, &c.id, end())
        .unwrap();
    record(c)
}

fn record(c: &Case) -> (Hook, SlowObserver) {
    let hook = c.hook();
    let Action::Prepare(p) = &hook.action else {
        unreachable!()
    };
    let clock = observer_time::Entry::capture()
        .unwrap()
        .start(p.started_ms)
        .unwrap();
    let state = history(c, &hook, |ctx| {
        let seed = ctx.slow_seed(&hook, &clock)?;
        let (consumer, pin) = ctx.pins.as_ref().unwrap();
        let turn =
            writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx)).unwrap();
        let guard = ctx.main_guard()?;
        let (next, stamp) = ctx
            .book
            .record_wait_stamped(pin, &turn, ctx.deadline, move |tx| guard.revalidate(tx))
            .unwrap();
        ctx.advance(next)?;
        Ok(seed.recorded(stamp))
    })
    .unwrap();
    (hook, state)
}

fn poll(c: &Case, hook: &Hook, observer: SlowObserver) -> Result<SlowStep, Refusal> {
    history(c, hook, |ctx| {
        ctx.history_slow(hook, observer, || true, None)
    })
}

fn past_git(c: &Case, hook: &Hook, observer: SlowObserver) -> SlowStep {
    match poll(c, hook, observer).unwrap() {
        SlowStep::Tree(probe, by) => {
            assert!(by <= Instant::now() + Duration::from_secs(1));
            poll(c, hook, probe.complete(None).unwrap()).unwrap()
        }
        other => other,
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn outage_spends_name_and_arrival_keeps_the_same_budget() {
    let mut c = live(Harness::ClaudeCode, 1500, RED);
    c.handoff(hooks::now().unwrap());
    let (hook, observer) = start(&c);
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
    c.id = c.f.register();
    let mut answer = None;
    c.event(|ctx| {
        answer = Some(ctx.resume_slow(&hook, observer, || true).unwrap());
    });
    let token = pending(answer.unwrap());
    assert_eq!(Step::slow_calls(), (0, 0));
    thread::sleep(Duration::from_millis(1500));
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

fn mark_stopped(c: &Case) {
    let id = squeal_keys::files::worktree_id(c.f.settings.root.to_str().unwrap());
    let mut ticket = c.f.service.writers[0]
        .submit(Job::new(id.clone(), Priority::Edit, move |tx| {
            tx.execute(
                "INSERT INTO meta VALUES('daemon-stopped:'||?,?)",
                [&id, r#"{"at":5,"tree":null,"untilStart":true}"#],
            )
        }))
        .unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(writer::Completion::Committed(1)) => true,
        _ => panic!("expected a single stop mark"),
    });
}

fn recorded(test: &str) -> Case {
    let c = live(Harness::ClaudeCode, 0, test);
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
        wait(|| {
            h.hook_status(end()).unwrap().files[0].phase == Some(squeal_scheduler::Phase::Settled)
        });
    });
    c.handoff(hooks::now().unwrap());
    c
}

#[test]
#[ignore = "requires paired Node executables"]
fn stopped_excuses_open_and_a_recorded_pass_never_holds() {
    for stopped in [false, true] {
        let c = if stopped {
            let c = live(Harness::ClaudeCode, 0, RED);
            c.handoff(hooks::now().unwrap());
            c
        } else {
            recorded("import test from 'node:test';test('green',()=>{});")
        };
        let (hook, observer) = start(&c);
        if stopped {
            mark_stopped(&c);
        }
        let SlowStep::Done(reply) = past_git(&c, &hook, observer) else {
            panic!("expected silent terminal")
        };
        silent(reply);
        history(&c, &hook, |ctx| {
            let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                ctx.pins.as_ref().unwrap().0.turn(tx)
            })
            .unwrap();
            assert!(turn.idle.is_some() && turn.holds == 0);
            Ok(())
        })
        .unwrap();
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn stopped_failure_keeps_the_hold_but_a_lost_vote_does_not_pay_news() {
    let c = recorded(RED);
    let (hook, observer) = start(&c);
    mark_stopped(&c);
    let SlowStep::Done(Reply::Answer {
        report: Some(report),
        answer: Answer::Block(text),
        ..
    }) = past_git(&c, &hook, observer)
    else {
        panic!("expected held recorded news")
    };
    let text = text.as_str().unwrap();
    assert!(
        text.contains("1 matched failure") && text.contains("owed") && text.contains("sq why"),
        "{text}"
    );
    history(&c, &hook, |ctx| {
        let consumer = ctx.pins.as_ref().unwrap().0.clone();
        let vote = Hook {
            action: Action::Verdict {
                report,
                accepted: false,
            },
            ..hook.clone()
        };
        hooks::drive::drive(ctx, &vote)?;
        let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn(tx)).unwrap();
        assert!(turn.idle.is_none() && turn.holds == 1);
        assert_eq!(immediate(ctx, Write::Prompt, |_| Ok(true))?, Applied::Done);
        assert_eq!(
            immediate(
                ctx,
                Write::End {
                    idle: Idle {
                        handoff_ms: Some(hooks::now()? as u64),
                        ..Idle::default()
                    },
                    at_revision: None
                },
                |_| Ok(true)
            )?,
            Applied::Done
        );
        Ok(())
    })
    .unwrap();
    let (hook, next) = record(&c);
    assert!(matches!(
        past_git(&c, &hook, next),
        SlowStep::Done(Reply::Answer {
            report: Some(_),
            answer: Answer::Block(_),
            ..
        })
    ));
}

#[test]
#[ignore = "requires paired Node executables"]
fn replacement_end_prompt_policy_and_cancel_do_not_spend_a_hold() {
    for cut in 0..4 {
        let c = live(Harness::ClaudeCode, 0, RED);
        let stamp = hooks::now().unwrap();
        c.handoff(stamp);
        let (hook, observer) = start(&c);
        let SlowStep::Tree(probe, _) = poll(&c, &hook, observer).unwrap() else {
            panic!("expected Git outside ownership")
        };
        history(&c, &hook, |ctx| {
            if cut == 1 {
                assert_eq!(immediate(ctx, Write::Prompt, |_| Ok(true))?, Applied::Done);
            }
            if cut <= 1 {
                assert_eq!(
                    immediate(
                        ctx,
                        Write::End {
                            idle: Idle {
                                handoff_ms: Some(stamp as u64),
                                ..Idle::default()
                            },
                            at_revision: None
                        },
                        |_| Ok(true)
                    )?,
                    Applied::Done
                );
            }
            Ok(())
        })
        .unwrap();
        if cut == 2 {
            fs::write(c.f.settings.root.join("squeal.config.json"), "{}").unwrap();
        }
        let r = history(&c, &hook, |ctx| {
            ctx.history_slow(&hook, probe.complete(None)?, || cut != 3, None)
        });
        assert!(matches!(r, Err(Refusal::Conflict)), "cut {cut}");
        history(&c, &hook, |ctx| {
            let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                ctx.pins.as_ref().unwrap().0.turn(tx)
            })
            .unwrap();
            assert!(turn.idle.is_some() && turn.holds == 0);
            Ok(())
        })
        .unwrap();
    }
}

#[path = "private.rs"]
mod private;
