use super::*;
use crate::socket::native::{Operation, Prior, Route, Stamp};

pub(super) fn peer(c: &Case) -> (Hook, Stamp) {
    c.f.service
        .unregister(&c.f.settings.root, &c.id, end())
        .unwrap();
    let mut hook = c.hook();
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.generation = None;
    let stamp = history(c, &hook, |ctx| {
        let consumer = &ctx.pins.as_ref().unwrap().0;
        Ok(
            writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx))
                .unwrap()
                .stamp(None),
        )
    })
    .unwrap();
    (hook, stamp)
}

fn unbound(route: Option<Route>, reply: Reply) -> crate::socket::Reply {
    assert!(route.is_none());
    Ok(reply.encode().unwrap())
}

fn dispatch(c: &Case, hook: &Hook, op: Operation) -> Result<(Route, Reply), Refusal> {
    native_hook(&c.f, hook, op)
}

fn admit(c: &Case, hook: &Hook, stamp: Stamp) -> WaitId {
    let (route, reply) = dispatch(
        c,
        hook,
        Operation::Admit {
            engine: None,
            prior: Prior::Expected(stamp),
        },
    )
    .unwrap();
    assert!(route == Route::Unbound);
    pending(reply)
}

#[test]
fn rotates_then_cancels_without_another_record() {
    let c = required(Harness::Codex);
    let (hook, stamp) = peer(&c);
    let before = c.f.service.writers[0].stats().submitted;
    let first = admit(&c, &hook, stamp);
    let observe = |action| {
        let (route, reply) = dispatch(&c, &control(&hook, action), Operation::Observe)?;
        assert!(route == Route::Unbound);
        Ok(reply)
    };
    let poll = Action::Poll(first.clone());
    let second = pending(observe(poll.clone()).unwrap());
    assert!(first != second);
    assert!(matches!(observe(poll), Err(Refusal::Conflict)));
    assert!(matches!(
        observe(Action::Cancel(first)),
        Err(Refusal::Conflict)
    ));
    let cancelled = observe(Action::Cancel(second.clone())).unwrap();
    assert!(cancelled == Reply::Cancelled(second.clone()));
    assert!(matches!(
        observe(Action::Poll(second)),
        Err(Refusal::Conflict)
    ));
    assert_eq!(c.f.service.writers[0].stats().submitted, before + 1);
}

fn control(hook: &Hook, action: Action) -> Hook {
    Hook {
        action,
        ..hook.clone()
    }
}

#[test]
fn stale_start_and_changed_settings_or_turn_are_not_authority() {
    let c = required(Harness::Codex);
    let (hook, stamp) = peer(&c);
    let service = &c.f.service;
    let settings = &c.f.settings;
    let before = service.writers[0].stats().submitted;
    let mut stale = stamp.clone();
    stale.turn += 1;
    for prior in [Prior::Missing, Prior::Paired, Prior::Expected(stale)] {
        assert!(
            service
                .peer_slow(settings, &hook, &prior, end(), unbound)
                .is_err()
        );
    }
    assert_eq!(service.writers[0].stats().submitted, before);
    let wait = admit(&c, &hook, stamp.clone());
    let poll = control(&hook, Action::Poll(wait.clone()));
    let mut changed = settings.clone();
    changed.home.push(".");
    assert!(matches!(
        service.observe(&changed, &poll, end(), unbound),
        Err(Refusal::Conflict)
    ));
    let cancel = control(&hook, Action::Cancel(wait));
    assert!(matches!(
        service.observe(&changed, &cancel, end(), unbound),
        Err(Refusal::Conflict)
    ));
    let value = service.observe(settings, &poll, end(), unbound).unwrap();
    let next = pending(Reply::decode(&value).unwrap());
    history(&c, &hook, |ctx| {
        assert_eq!(immediate(ctx, Write::Prompt, |_| Ok(true))?, Applied::Done);
        Ok(())
    })
    .unwrap();
    let after_prompt = service.writers[0].stats().submitted;
    assert!(matches!(
        dispatch(&c, &control(&hook, Action::Poll(next)), Operation::Observe),
        Err(Refusal::Conflict)
    ));
    assert!(matches!(
        service.peer_slow(settings, &hook, &Prior::Expected(stamp), end(), unbound),
        Err(Refusal::Conflict)
    ));
    assert_eq!(service.writers[0].stats().submitted, after_prompt);
}

#[test]
fn expired_entry_does_not_record_and_policy_movement_spends_the_poll() {
    let c = required(Harness::ClaudeCode);
    let (hook, stamp) = peer(&c);
    let mut expired = hook.clone();
    let Action::Prepare(p) = &mut expired.action else {
        unreachable!()
    };
    p.started_ms -= 3_600_001;
    let service = &c.f.service;
    let settings = &c.f.settings;
    let before = service.writers[0].stats().submitted;
    assert!(
        service
            .peer_slow(
                settings,
                &expired,
                &Prior::Expected(stamp.clone()),
                end(),
                unbound
            )
            .is_err()
    );
    assert_eq!(service.writers[0].stats().submitted, before);
    let poll = control(&hook, Action::Poll(admit(&c, &hook, stamp)));
    let path = settings.root.join("squeal.config.json");
    let original = fs::read(&path).unwrap();
    fs::write(&path, "{}").unwrap();
    assert!(matches!(
        service.observe(settings, &poll, end(), unbound),
        Err(Refusal::Conflict)
    ));
    fs::write(&path, original).unwrap();
    assert!(matches!(
        service.observe(settings, &poll, end(), unbound),
        Err(Refusal::Conflict)
    ));
}

#[path = "arrival.rs"]
mod arrival;
#[path = "resting.rs"]
mod resting;

#[test]
#[ignore = "requires paired Node executables"]
fn checked_out_cancel_and_same_ms_end_both_defeat_peer_hold() {
    use std::rc::Rc;
    for cut in 0..3 {
        let c = Rc::new(live(Harness::ClaudeCode, 0, RED));
        let (hook, stamp) = peer(&c);
        let id = admit(&c, &hook, stamp);
        let at = hooks::now().unwrap();
        let handoff = move |c: &Case, hook: &Hook| {
            history(c, hook, |ctx| {
                assert_eq!(
                    immediate(
                        ctx,
                        Write::End {
                            idle: Idle {
                                handoff_ms: Some(at as u64),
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
            .unwrap()
        };
        handoff(&c, &hook);
        let inside = c.clone();
        let cancel = control(&hook, Action::Cancel(id.clone()));
        if cut == 0 {
            Step::before_slow_check(move |_| {
                let value = inside
                    .f
                    .service
                    .observe(&inside.f.settings, &cancel, end(), unbound)
                    .unwrap();
                assert!(matches!(
                    Reply::decode(&value).unwrap(),
                    Reply::Cancelled(_)
                ));
            });
        } else if cut == 1 {
            let original = hook.clone();
            Step::before_slow_effect(move || handoff(&inside, &original));
        }
        let result = c.f.service.observe(
            &c.f.settings,
            &control(&hook, Action::Poll(id)),
            end(),
            |route, reply| {
                assert!(matches!(route, Some(Route::History(_))));
                assert!(matches!(
                    reply,
                    Reply::Answer {
                        answer: Answer::Block(_),
                        ..
                    }
                ));
                Ok(reply.encode().unwrap())
            },
        );
        if cut == 2 {
            result.unwrap();
        } else {
            assert!(result.is_err());
        }
        history(&c, &hook, |ctx| {
            let consumer = &ctx.pins.as_ref().unwrap().0;
            let turn =
                writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn(tx)).unwrap();
            assert_eq!(turn.holds, i64::from(cut == 2));
            assert_eq!(turn.idle.is_some(), cut != 2);
            Ok(())
        })
        .unwrap();
    }
}

#[test]
fn stopped_pair_waits_for_the_other_requester() {
    stopped_pair(Harness::Codex);
}

#[test]
fn claude_code_stopped_pair_waits_for_the_other_requester() {
    stopped_pair(Harness::ClaudeCode);
}

fn stopped_pair(harness: Harness) {
    use crate::lifecycle::PIN_WAIT;
    use std::sync::mpsc::channel;
    let c = required(harness);
    let (hook, stamp) = peer(&c);
    let owner = &c.f.service.lifecycle;
    let (start, started) = channel();
    let (wait, waiting) = channel();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            owner
                .live_requester(end(), || {
                    start.send(()).unwrap();
                    // Disconnect if the other Stop gave up instead of waiting.
                    let _ = waiting.recv();
                    Ok(())
                })
                .unwrap();
        });
        started.recv().unwrap();
        PIN_WAIT.set(Some(wait));
        let result = dispatch(
            &c,
            &hook,
            Operation::Admit {
                engine: None,
                prior: Prior::Expected(stamp),
            },
        );
        drop(PIN_WAIT.take());
        pending(result.unwrap().1);
    });
}
