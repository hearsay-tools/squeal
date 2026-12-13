use super::*;
use crate::{
    consumers::Key,
    service::{HistoryAccess, HistoryRequest},
    socket::native::Prior,
};

fn prior(f: &Fixture, h: &Hook) -> Prior {
    let wt = squeal_store::layout::worktree_id_of_real_path(f.settings.root.to_str().unwrap());
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        let c = Key::new(&wt, "s", h.agent.as_str().unwrap())?
            .resolve(tx)?
            .unwrap();
        Ok(Prior::Expected(c.turn_stamp(tx)?.stamp(c.leave_stamp(tx)?)))
    })
    .unwrap()
}

fn peer(
    f: &Fixture,
    h: &Hook,
    run: impl FnOnce(&mut hooks::Live<'_>) -> Result<Reply, Refusal>,
) -> Result<Reply, Refusal> {
    let value = HistoryAccess(&f.service).admit(
        &f.settings,
        h,
        HistoryRequest::Prepare(None),
        end(),
        |access| run(access.call()?)?.encode().map_err(Into::into),
    )?;
    Ok(Reply::decode(&value).unwrap())
}

fn main(active: bool) -> Hook {
    let mut h = stop(
        "main",
        Event::Stop {
            active,
            guarded: false,
        },
    );
    h.harness = Harness::Codex;
    h
}

#[test]
fn quiet_history_ends_without_ensure() {
    let f = Fixture::new();
    let h = main(true);
    peer(&f, &h, |ctx| {
        in_turn(ctx, &h, || {})?;
        Ok(Miss)
    })
    .unwrap();
    let expected = prior(&f, &h);
    let result = peer(&f, &h, |ctx| {
        use std::ops::ControlFlow::Break;
        let Break(reply) = ctx.historical_fast(&h, &expected)? else {
            panic!("unexpected wait")
        };
        Ok(reply)
    });
    assert!(
        matches!(
            result,
            Ok(Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            })
        ),
        "{:?}",
        result.err()
    );
}

#[test]
fn ordinary_history_refuses_launch_eligible_without_consuming_the_turn() {
    let f = Fixture::new();
    let h = main(false);
    peer(&f, &h, |ctx| {
        in_turn(ctx, &h, || {})?;
        Ok(Miss)
    })
    .unwrap();
    let expected = prior(&f, &h);
    let result = peer(&f, &h, |ctx| {
        let _ = ctx.historical_fast(&h, &expected)?;
        panic!("launch still eligible");
    });
    assert!(matches!(result, Err(Refusal::Unavailable)));
    assert!(prior(&f, &h) == expected);
}
