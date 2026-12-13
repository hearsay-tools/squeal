use super::*;

fn history(
    f: &Fixture,
    hook: &Hook,
    run: impl FnOnce(&mut hooks::Call<'_>) -> Result<Reply, Refusal>,
) -> crate::socket::Reply {
    HistoryAccess(&f.service).admit(
        &f.settings,
        hook,
        HistoryRequest::Prepare(None),
        end(),
        |h| {
            run(h.call()?)?;
            panic!("lost authority must not publish a stamp")
        },
    )
}

#[test]
fn a_later_engine_invalidates_the_previously_resolved_history_call() {
    let hook = slow();
    let f = registered(&hook);
    let op = selected(&f, &hook);
    let response = history(&f, &hook, |ctx| {
        f.register();
        let answer = ctx.prelude(&hook, &op, false);
        let c = &ctx.pins.as_ref().unwrap().0;
        writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            assert!(c.read(tx, Slot::StopWait)?.stored().is_none());
            Ok(())
        })
        .unwrap();
        answer
    });
    assert_eq!(response, Err(Refusal::Conflict));
}

#[test]
fn live_preflight_rejects_both_a_writer_in_flight_and_its_superseded_turn() {
    let hook = slow();
    let f = registered(&hook);
    let id = f.register();
    let response = f
        .service
        .event(&f.settings.root, &id, &hook, end(), |ctx, hook| {
            let (c, p) = ctx.pins.clone().unwrap();
            let writing = ctx.book.writing(&p, None, true, end()).unwrap();
            assert!(matches!(
                ctx.prelude(hook, &Operation::EnginePreflight(id.clone()), false),
                Err(Refusal::Busy)
            ));
            writing.finish(false).unwrap();
            ctx.book
                .immediate(&p, &c, settlement::Action::ResetPrompt, end(), |_| Ok(true))
                .unwrap();
            ctx.prelude(hook, &Operation::EnginePreflight(id.clone()), false)?;
            panic!("must not follow a prompt to its replacement turn")
        });
    assert_eq!(response, Err(Refusal::Conflict));
}

#[test]
fn history_stop_and_durable_turn_are_checked_in_the_mutation_not_only_before_submit() {
    for hook in [slow(), child(false)] {
        for rotate in [false, true] {
            let f = registered(&hook);
            let op = selected(&f, &hook);
            let result = history(&f, &hook, |ctx| {
                let (c, p) = ctx.pins.clone().unwrap();
                let release = f.stall();
                let change = c.clone();
                // Hold an earlier same-root FIFO job until the prelude is also queued.
                let mut earlier = ctx
                    .book
                    .synchronize(&p, end(), move |tx| {
                        if rotate {
                            change.advance_turn(tx)?;
                        } else {
                            tx.execute(
                                "INSERT INTO meta VALUES('daemon-stopped:'||?,?)",
                                [
                                    &change.key().identity().worktree_id,
                                    r#"{"at":5,"tree":null,"untilStart":true}"#,
                                ],
                            )?;
                        }
                        Ok(())
                    })
                    .unwrap();
                let writer = &f.service.writers[0];
                let submitted = writer.stats().submitted;
                let result = thread::scope(|scope| {
                    scope.spawn(move || {
                        wait(|| writer.stats().submitted > submitted);
                        release.send(()).unwrap();
                    });
                    ctx.prelude(&hook, &op, false)
                });
                assert!(matches!(
                    earlier.poll(),
                    Some(writer::Completion::Committed(()))
                ));
                writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                    assert!(c.read(tx, Slot::StopWait)?.stored().is_none());
                    assert!(c.leave_stamp(tx)?.is_none());
                    Ok(())
                })
                .unwrap();
                result
            });
            assert_eq!(result, Err(Refusal::Conflict));
        }
    }
}

#[test]
fn lost_ticket_returns_no_stamp_and_quarantines_even_a_later_commit() {
    let hook = slow();
    let f = registered(&hook);
    let op = selected(&f, &hook);
    let result = history(&f, &hook, |ctx| {
        let (c, p) = ctx.pins.clone().unwrap();
        let release = f.stall();
        let writer = &f.service.writers[0];
        let submitted = writer.stats().submitted;
        ctx.deadline = Instant::now() + Duration::from_millis(500);
        let result = ctx.prelude(&hook, &op, false);
        assert_eq!(writer.stats().submitted, submitted + 1);
        release.send(()).unwrap();
        ctx.book.drain().unwrap();
        assert_eq!(ctx.book.quiescent(&p), Err(receipts::Error::Busy));
        writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            assert!(c.read(tx, Slot::StopWait)?.waits(hook.harness));
            Ok(())
        })
        .unwrap();
        result
    });
    assert_eq!(result, Err(Refusal::Unavailable));
}

#[test]
fn a_preflight_selected_without_an_engine_cannot_follow_a_registration() {
    for hook in [child(false), slow()] {
        let f = registered(&hook);
        let key = hooks::history::validate(&f.settings, &hook).unwrap();
        let old = writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
            Ok(key.resolve(tx)?.unwrap().turn_stamp(tx)?)
        })
        .unwrap();
        let reject = |engine: Option<String>, reason: Refusal| {
            for op in [
                Operation::preflight(engine.clone()),
                mutation(&hook, engine, old.stamp(None)),
            ] {
                assert_eq!(
                    f.service.dispatch(
                        Request::Native {
                            settings: f.settings.clone(),
                            op,
                            hook: hook.clone(),
                        },
                        end()
                    ),
                    Err(reason)
                );
            }
            writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
                assert!(old.current(tx)?);
                assert!(old.consumer().leave_stamp(tx)?.is_none());
                assert!(old.consumer().read(tx, Slot::StopWait)?.stored().is_none());
                Ok(())
            })
            .unwrap();
        };
        let id = f.register();
        reject(None, Refusal::Conflict);
        f.service.unregister(&f.settings.root, &id, end()).unwrap();
        reject(Some(id.clone()), Refusal::NotRegistered);
        assert_ne!(id, f.register());
        reject(Some(id), Refusal::Conflict);
    }
}

#[test]
fn a_mutation_selected_before_same_ms_renewal_or_turn_movement_changes_no_slot() {
    use crate::{
        hook_registration::{self, Inputs},
        lifecycle::Open,
    };
    for hook in [child(false), slow()] {
        for renew in [false, true] {
            let f = registered(&hook);
            let mut selected = None;
            HistoryAccess(&f.service)
                .admit(
                    &f.settings,
                    &hook,
                    HistoryRequest::Prepare(None),
                    end(),
                    |h| {
                        let ctx = h.call()?;
                        let (c, p) = ctx.pins.clone().unwrap();
                        let old = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                            Ok(c.turn_stamp(tx)?.stamp(None))
                        })
                        .unwrap();
                        if renew {
                            let inputs = Inputs {
                                scratch: ctx.scratch,
                                env: ctx.env,
                                presence: ctx.presence()?,
                            };
                            let next = hook_registration::open(
                                ctx.owner,
                                &mut ctx.fence,
                                Open::Repeat(&c),
                                hook.harness,
                                None,
                                c.registered_at(),
                                inputs,
                                ctx.deadline,
                            )?
                            .unwrap()
                            .consumer;
                            assert_eq!(next.registered_at(), c.registered_at());
                            assert!(next.generation() != c.generation());
                            ctx.adopt(next)?;
                        } else {
                            let next = ctx
                                .book
                                .immediate(&p, &c, settlement::Action::ResetPrompt, end(), |_| {
                                    Ok(true)
                                })
                                .unwrap();
                            ctx.advance(next)?;
                        }
                        let next = ctx.pins.as_ref().unwrap().0.clone();
                        selected = Some((old, next));
                        Ok(squeal_json::object! {})
                    },
                )
                .unwrap();
            let (old, next) = selected.unwrap();
            let op = mutation(&hook, None, old.clone());
            let submitted = f.service.writers[0].stats().submitted;
            let result = f.service.dispatch(
                Request::Native {
                    settings: f.settings.clone(),
                    hook: hook.clone(),
                    op,
                },
                end(),
            );
            writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
                assert!(next.turn_stamp(tx)?.stamp(None) != old);
                assert!(next.leave_stamp(tx)?.is_none());
                assert!(next.read(tx, Slot::StopWait)?.stored().is_none());
                Ok(())
            })
            .unwrap();
            assert_eq!(f.service.writers[0].stats().submitted, submitted);
            assert_eq!(result, Err(Refusal::Conflict));
        }
    }
}
