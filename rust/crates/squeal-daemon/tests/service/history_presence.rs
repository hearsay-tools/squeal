use super::private::{assert_history, offline};
use super::*;
use crate::hook_presence::Decision;

// Move the owner's SQL evidence after the last pre-submit check. The writer
// guard must prevent a turn change independently of the final read.
fn change_after_projection(ctx: &mut hooks::Live<'_>) -> Reply {
    assert_history(ctx);
    let (c, p) = ctx.pins.as_ref().unwrap();
    let stamp = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| c.turn_stamp(tx)).unwrap();
    let guard = ctx.main_guard()?;
    ctx.recheck()?;
    let id = ctx.key.identity().worktree_id.clone();
    let mut mark = ctx
        .book
        .synchronize(p, ctx.deadline, move |tx| {
            tx.execute(
                "INSERT INTO meta VALUES('daemon-stopped:'||?,?)",
                [&id, r#"{"at":5,"tree":null,"untilStart":true}"#],
            )
        })
        .unwrap();
    let result = ctx.book.immediate(
        p,
        c,
        settlement::Action::ResetPrompt,
        ctx.deadline,
        move |tx| guard.revalidate(tx),
    );
    assert!(matches!(
        mark.poll(),
        Some(writer::Completion::Committed(1))
    ));
    assert!(matches!(result, Err(settlement::Error::Stale)));
    assert!(writer::snapshot(ctx.scratch, StoreKind::Main, |tx| stamp.current(tx)).unwrap());
    assert!(ctx.presence().is_err());
    Ok(object! {}) // final recheck must reject this reply
}

#[test]
fn peer_and_private_reject_the_changed_projection_and_guard_the_immediate_job() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    let result = history(s, &f.settings, &hook, |h| {
        change_after_projection(h.call()?)
    });
    assert_eq!(result, Err(Refusal::Unavailable));
    history(s, &f.settings, &hook, |h| {
        assert_eq!(
            h.history_presence()?.decision(),
            Decision::Stopped { until_start: true }
        );
        epoch(h)
    })
    .unwrap();
    let (_tmp, scratch, settings, g) = offline();
    let mut private =
        receipts::Private::<hooks::Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let result = private.with_call(
        &settings,
        &prepare("main", Some(g)),
        None,
        change_after_projection,
    );
    assert_eq!(result, Err(Refusal::Unavailable));
    private.close().unwrap();
}

#[test]
fn a_registered_peer_does_not_lend_an_engine_and_a_retired_epoch_cannot_convert() {
    let f = Fixture::new();
    let s = &f.service;
    let linked = peer(&f, "linked");
    let id = f.register();
    let live = prepare("main", Some(open(s, &f.settings)));
    s.event(&f.settings.root, &id, &live, end(), |ctx, _| {
        assert_eq!(ctx.engine()?.incarnation(), id);
        assert!(matches!(ctx.main_guard(), Err(Refusal::Unavailable)));
        Ok(squeal_hooks::Reply::Miss)
    })
    .unwrap();
    let hook = prepare("main", Some(open(s, &linked)));
    let result = history(s, &linked, &hook, |h| {
        assert_history(h.call()?);
        s.tick(Instant::now() + Duration::from_secs(61));
        // 032-383: the main root's engine keeps the clone.
        assert!(!s.registry.lock().unwrap().stopping);
        assert!(matches!(h.call(), Err(Refusal::Conflict)));
        Ok(object! {})
    });
    assert_eq!(result, Err(Refusal::Conflict));
}
