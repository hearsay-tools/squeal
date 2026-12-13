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
    let response = history(&f, &hook, |ctx| {
        f.register();
        let answer = ctx.prelude(&hook, &Operation::RecordWait, false);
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
                ctx.prelude(hook, &Operation::Preflight, false),
                Err(Refusal::Busy)
            ));
            writing.finish(false).unwrap();
            ctx.book
                .immediate(&p, &c, settlement::Action::ResetPrompt, end(), |_| Ok(true))
                .unwrap();
            ctx.prelude(hook, &Operation::Preflight, false)?;
            panic!("must not follow a prompt to its replacement turn")
        });
    assert_eq!(response, Err(Refusal::Conflict));
}

#[test]
fn history_stop_and_durable_turn_are_checked_in_the_mutation_not_only_before_submit() {
    for (hook, op) in [
        (slow(), Operation::RecordWait),
        (child(false), Operation::Leave),
    ] {
        for rotate in [false, true] {
            let f = registered(&hook);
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
    let result = history(&f, &hook, |ctx| {
        let (c, p) = ctx.pins.clone().unwrap();
        let release = f.stall();
        let writer = &f.service.writers[0];
        let submitted = writer.stats().submitted;
        ctx.deadline = Instant::now() + Duration::from_millis(500);
        let result = ctx.prelude(&hook, &Operation::RecordWait, false);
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
