use super::*;
use crate::socket::native::{Prior, Route, Stamp};

fn peer(c: &Case) -> (Hook, Stamp) {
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

fn admit(c: &Case, hook: &Hook, stamp: Stamp) -> WaitId {
    let value =
        c.f.service
            .peer_slow(&c.f.settings, hook, &Prior::Expected(stamp), end(), unbound)
            .unwrap();
    pending(Reply::decode(&value).unwrap())
}

#[test]
fn rotates_then_cancels_without_another_record() {
    let c = required(Harness::Codex);
    let (hook, stamp) = peer(&c);
    let before = c.f.service.writers[0].stats().submitted;
    let first = admit(&c, &hook, stamp);
    let observe = |action| {
        c.f.service.observe(
            &c.f.settings,
            &Hook {
                action,
                ..hook.clone()
            },
            end(),
            unbound,
        )
    };
    let poll = Action::Poll(first.clone());
    let second = pending(Reply::decode(&observe(poll.clone()).unwrap()).unwrap());
    assert!(first != second);
    assert!(matches!(observe(poll), Err(Refusal::Conflict)));
    assert!(matches!(
        observe(Action::Cancel(first)),
        Err(Refusal::Conflict)
    ));
    let cancelled = observe(Action::Cancel(second.clone())).unwrap();
    assert!(Reply::decode(&cancelled).unwrap() == Reply::Cancelled(second.clone()));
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
        service.observe(
            settings,
            &control(&hook, Action::Poll(next)),
            end(),
            unbound
        ),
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

#[test]
#[ignore = "requires paired Node executables"]
fn peer_spends_name_then_first_engine_pending_binds_once_and_takes_stamped_hold() {
    let mut c = live(Harness::ClaudeCode, 2000, RED);
    c.handoff(hooks::now().unwrap());
    let (hook, stamp) = peer(&c);
    let first = admit(&c, &hook, stamp);
    let second =
        c.f.service
            .observe(
                &c.f.settings,
                &control(&hook, Action::Poll(first)),
                end(),
                unbound,
            )
            .unwrap();
    let id = pending(Reply::decode(&second).unwrap());
    c.id = c.f.register();
    let poll = control(&hook, Action::Poll(id.clone()));
    let bound =
        c.f.service
            .observe(&c.f.settings, &poll, end(), |route, reply| {
                assert!(route == Some(Route::Engine(c.id.clone())));
                Ok(reply.encode().unwrap())
            })
            .unwrap();
    let token = pending(Reply::decode(&bound).unwrap());
    for spent in [
        poll,
        control(&hook, Action::Cancel(id)),
        control(&hook, Action::Cancel(token.clone())),
    ] {
        assert!(matches!(
            c.f.service.observe(&c.f.settings, &spent, end(), unbound),
            Err(Refusal::Conflict)
        ));
    }
    assert_eq!(Step::slow_calls(), (0, 0));
    thread::sleep(Duration::from_millis(2010));
    let Reply::Answer {
        answer: Answer::Block(text),
        ..
    } = c.send(Action::Poll(token)).unwrap()
    else {
        panic!("lost stamped hold")
    };
    assert!(text.as_str().unwrap().contains("after 2 s"));
    assert_eq!(Step::slow_calls(), (0, 0));
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
}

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
