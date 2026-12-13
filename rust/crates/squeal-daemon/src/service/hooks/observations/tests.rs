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
