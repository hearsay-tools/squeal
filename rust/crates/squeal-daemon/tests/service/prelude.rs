use super::*;
use crate::{
    consumers::{self, Slot},
    service::{HistoryAccess, HistoryRequest},
    settlement,
    socket::native::{Operation, Prior, Reply, Stamp},
};

fn mutation(hook: &Hook, engine: Option<String>, expected: Stamp) -> Operation {
    if hook.agent == "main" {
        Operation::RecordWait { engine, expected }
    } else {
        Operation::Leave { engine, expected }
    }
}

fn selected(f: &Fixture, hook: &Hook) -> Operation {
    let Reply::Prelude {
        stamp: Some(expected),
        ..
    } = peer(f, hook, Operation::Preflight).unwrap()
    else {
        panic!()
    };
    mutation(hook, None, expected)
}

fn slow() -> Hook {
    let mut hook = prepare("main", None);
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.event = Event::StopSlow { guarded: false };
    hook
}

fn peer(f: &Fixture, hook: &Hook, op: Operation) -> Result<Reply, Refusal> {
    let answer = HistoryAccess(&f.service).admit(
        &f.settings,
        hook,
        HistoryRequest::Prepare(None),
        end(),
        |history| {
            history
                .call()?
                .prelude(hook, &op, op == Operation::Preflight)?
                .encode(&op, hook)
        },
    )?;
    Reply::decode(&op, hook, &answer)
}

#[test]
fn preflight_observes_absence_but_a_mutation_cannot_claim_it() {
    let f = Fixture::new();
    let hook = slow();
    assert!(matches!(
        peer(&f, &hook, Operation::Preflight),
        Ok(Reply::Prelude {
            eligible: true,
            stamp: None
        })
    ));
    assert!(matches!(
        peer(
            &f,
            &hook,
            mutation(
                &hook,
                None,
                Stamp {
                    generation: Generation(format!("g{}", "0".repeat(32))),
                    turn: 0,
                    leave: None
                }
            )
        ),
        Err(Refusal::NotRegistered)
    ));
}

fn child(fork: bool) -> Hook {
    let mut hook = prepare("kid", None);
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.event = Event::SubagentStop { active: true, fork };
    hook
}

fn registered(hook: &Hook) -> Fixture {
    let f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true}}"#,
    )
    .unwrap();
    let v = f
        .service
        .dispatch(
            checked_request(
                &f.service,
                &f.settings,
                Hook {
                    harness: hook.harness,
                    session: hook.session.clone(),
                    agent: hook.agent.clone(),
                    action: Lifecycle::Open {
                        process: None,
                        origin: Origin::Start {
                            source: Some("startup".into()),
                        },
                    },
                },
            ),
            end(),
        )
        .unwrap();
    assert!(matches!(
        LifecycleReply::decode(&v),
        Ok(LifecycleReply::Opened(_))
    ));
    f
}

fn checked(ctx: &mut hooks::Call<'_>, hook: &Hook, mutate: bool) -> Result<(), Refusal> {
    let (c, _) = ctx.pins.clone().unwrap();
    let (before, prior_turn) = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        assert!(!c.read(tx, Slot::StopWait)?.waits(hook.harness));
        assert!(c.leave_stamp(tx)?.is_none());
        Ok((c.turn_stamp(tx)?, c.turn(tx)?))
    })
    .unwrap();
    let engine = ctx.engine().ok().map(|h| h.incarnation().to_owned());
    let op = &if mutate {
        mutation(hook, engine, before.stamp(None))
    } else {
        Operation::preflight(engine)
    };
    let answer = ctx.prelude(hook, op, false)?;
    let wire = answer.encode(op, hook)?;
    let Reply::Prelude {
        eligible: false,
        stamp: Some(stamp),
    } = Reply::decode(op, hook, &wire)?
    else {
        panic!("expected a committed stamp without launch permission")
    };
    ctx.recheck()?;
    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        assert!(before.current(tx)?);
        assert!(stamp.generation == *c.generation());
        let marked = matches!(op, Operation::Leave { .. });
        assert_eq!(stamp.leave.is_some(), marked);
        assert_eq!(
            c.read(tx, Slot::StopWait)?.waits(hook.harness),
            matches!(op, Operation::RecordWait { .. })
        );
        if !mutate {
            assert!(stamp == before.stamp(None));
        } else {
            let prior = Prior::Expected(stamp);
            let mark = consumers::compare_prior(tx, &ctx.key, Some(&c), hook, &prior)?;
            assert_eq!(mark.is_some(), marked);
        }
        assert!(c.turn(tx)? == prior_turn);
        Ok(())
    })
    .unwrap();
    Ok(())
}

#[test]
fn preflight_wait_and_leave_use_the_same_real_evidence_on_all_three_owners() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for (hook, mutate) in [(slow(), false), (slow(), true), (child(false), true)] {
        let f = registered(&hook);
        let id = f.register();
        f.service
            .event(&f.settings.root, &id, &hook, end(), |ctx, hook| {
                checked(ctx, hook, mutate)?;
                Ok(squeal_hooks::Reply::Miss)
            })
            .unwrap();

        let f = registered(&hook);
        HistoryAccess(&f.service)
            .admit(
                &f.settings,
                &hook,
                HistoryRequest::Prepare(None),
                end(),
                |h| {
                    checked(h.call()?, &hook, mutate)?;
                    Ok(squeal_json::object! {})
                },
            )
            .unwrap();
        assert!(f.service.stats()["roots"].as_array().unwrap().is_empty());

        // Drop the service, writers and real lifetime guard before opening privately.
        let mut f = registered(&hook);
        let _dir = std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap());
        let scratch = f.service.scratch.clone();
        let settings = f.settings.clone();
        drop(f);
        let mut owner =
            receipts::Private::<hooks::Continuation>::open(&scratch, &settings.root, end())
                .unwrap();
        owner
            .with_call(&settings, &hook, None, |ctx| checked(ctx, &hook, mutate))
            .unwrap();
        owner.close().unwrap();
        assert!(!scratch.socket().unwrap().exists());
    }
}

#[test]
fn guarded_and_unrequired_wait_never_submit_but_full_budget_still_records() {
    let mut hook = slow();
    hook.harness = Harness::Antigravity;
    let f = registered(&hook);
    let op = selected(&f, &hook);
    let s = &f.service;
    let before = s.writers[0].stats().submitted;
    let mut guarded = hook.clone();
    let Action::Prepare(p) = &mut guarded.action else {
        unreachable!()
    };
    p.event = Event::StopSlow { guarded: true };
    assert!(matches!(
        peer(&f, &guarded, op.clone()),
        Err(Refusal::Invalid)
    ));
    assert!(matches!(
        peer(&f, &slow(), op.clone()),
        Err(Refusal::Conflict)
    ));
    fs::write(f.settings.root.join("squeal.config.json"), "{}").unwrap();
    assert!(matches!(
        peer(&f, &hook, op.clone()),
        Err(Refusal::Unavailable)
    ));
    assert_eq!(s.writers[0].stats().submitted, before);
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true}}"#,
    )
    .unwrap();
    HistoryAccess(s)
        .admit(
            &f.settings,
            &hook,
            HistoryRequest::Prepare(None),
            end(),
            |h| {
                let ctx = h.call()?;
                let (c, p) = ctx.pins.clone().unwrap();
                let next = ctx
                    .book
                    .immediate(
                        &p,
                        &c,
                        settlement::Action::CountHold { holds: 0 },
                        end(),
                        |_| Ok(true),
                    )
                    .unwrap();
                ctx.advance(next)?;
                checked(ctx, &hook, true)?;
                assert_eq!(
                    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| c.turn(tx))
                        .unwrap()
                        .holds,
                    1
                );
                Ok(squeal_json::object! {})
            },
        )
        .unwrap();
}

#[path = "prelude/races.rs"]
mod races;

#[test]
fn leave_requires_a_real_registered_child_and_only_preflight_can_offer_launch() {
    let hook = child(false);
    let f = registered(&hook);
    let op = selected(&f, &hook);
    let before = f.service.writers[0].stats().submitted;
    assert!(matches!(
        peer(&f, &child(true), op.clone()),
        Err(Refusal::Invalid)
    ));
    let mut absent = hook.clone();
    absent.agent = "another".into();
    assert!(matches!(
        peer(&f, &absent, op.clone()),
        Err(Refusal::NotRegistered)
    ));
    assert_eq!(f.service.writers[0].stats().submitted, before);
    let Reply::Prelude {
        eligible: false,
        stamp: Some(marked),
    } = peer(&f, &hook, op).unwrap()
    else {
        panic!("expected leave")
    };
    let Reply::Prelude {
        eligible: true,
        stamp: Some(plain),
    } = peer(&f, &hook, Operation::Preflight).unwrap()
    else {
        panic!("expected separate preflight")
    };
    assert!(marked.leave.is_some() && plain.leave.is_none());
    assert!(marked.generation == plain.generation && marked.turn == plain.turn);
    assert_eq!(f.service.writers[0].stats().submitted, before + 1);
}
