use super::*;
use crate::service::hooks::drive::FirstStep;

#[test]
fn cancel_after_pending_grace_leaves_no_registration() {
    let f = Fixture::new();
    let h = main(false);
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"waitMs":1500}}"#,
    )
    .unwrap();
    stopped(&f);
    write(&f, PENDING);
    let FirstStep::Delay(state, 1..=100) = peer(&f, &h, |ctx| {
        ctx.recorded_first(&h, &Prior::Missing, None, || panic!("early win"))
    })
    .unwrap() else {
        panic!("missing grace")
    };
    assert!(turn(&f, &h).is_none());
    write(&f, "DELETE FROM test_file_keys");
    let result = peer(&f, &h, |ctx| {
        ctx.recorded_first(&h, &Prior::Missing, Some(state), || Err(Refusal::Busy))
    });
    assert!(matches!(result, Err(Refusal::Busy)));
    assert!(turn(&f, &h).is_none());
}

#[test]
fn private_git_releases_lifetime_then_ends_on_the_original_clock_without_debt() {
    let mut f = Fixture::new();
    let h = main(false);
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"checks":[{"name":"suite","runner":"vitest","at":"stop"}]}"#,
    )
    .unwrap();
    stopped(&f);
    let key = key(&f, &h);
    let scratch = f.service.scratch.clone();
    let settings = f.settings.clone();
    let _dir = std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap());
    drop(f);
    let open = || Private::<hooks::Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let mut owner = open();
    let (probe, deadline) = owner
        .with_call(&settings, &h, None, |ctx| {
            let FirstStep::Tree(probe, by) =
                ctx.recorded_first(&h, &Prior::Missing, None, || panic!("early win"))?
            else {
                panic!("expected Git");
            };
            assert_eq!(by + Duration::from_millis(750), ctx.deadline);
            Ok((probe, ctx.deadline))
        })
        .unwrap();
    owner.close().unwrap();
    let state = probe.outside(&scratch, &settings).unwrap();
    assert!((size_of_val(&state) + 21..1024).contains(&state.retention()));
    let mut owner = open();
    let mut won = false;
    owner
        .with_call(&settings, &h, None, |ctx| {
            let FirstStep::Done(reply) =
                ctx.recorded_first(&h, &Prior::Missing, Some(state), || {
                    won = true;
                    Ok(())
                })?
            else {
                panic!("second probe");
            };
            assert!(won);
            assert_eq!(deadline, ctx.deadline);
            let c = &ctx.pins.as_ref().unwrap().0;
            assert!(
                matches!(&reply, Reply::Answer {generation:Some(g), ..} if g == c.generation())
            );
            silent(reply);
            Ok(())
        })
        .unwrap();
    owner.close().unwrap();
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        let c = key.resolve(tx)?.unwrap();
        assert!(crate::context::owed(tx, &c)?.is_none());
        let turn = c.turn(tx)?;
        assert_eq!(turn.holds, 0);
        assert!(turn.idle.unwrap().handoff_at.is_some());
        Ok(())
    })
    .unwrap();
}

#[test]
fn only_a_missing_nonquiet_main_under_checked_stop_can_win() {
    let f = Fixture::new();
    let h = main(false);
    let call = |h: &Hook, prior| {
        peer(&f, h, |ctx| {
            ctx.recorded_first(h, prior, None, || panic!("ineligible"))
        })
    };
    assert!(matches!(
        call(&h, &Prior::Missing),
        Err(Refusal::Unavailable)
    ));
    stopped(&f);
    assert!(matches!(
        call(&main(true), &Prior::Missing),
        Err(Refusal::Invalid)
    ));
    assert!(matches!(call(&h, &Prior::Paired), Err(Refusal::Invalid)));
    let child = stop(
        "child",
        Event::SubagentStop {
            active: false,
            fork: false,
        },
    );
    assert!(matches!(
        call(&child, &Prior::Missing),
        Err(Refusal::Invalid)
    ));
    assert!(turn(&f, &h).is_none());
    peer(&f, &h, |ctx| in_turn(ctx, &h, || {})).unwrap();
    let expected = prior(&f, &h);
    assert!(matches!(call(&h, &Prior::Missing), Err(Refusal::Conflict)));
    assert!(prior(&f, &h) == expected);
}
