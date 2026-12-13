use super::*;
use crate::service::{HistoryAccess, HistoryRequest};
use std::ops::ControlFlow::Continue;

#[test]
fn peer_delay_does_not_park_or_reserve_a_receipt() {
    let f = Fixture::new();
    let generation = open(&f.service, &f.settings);
    let mut hook = prepare("main", Some(generation));
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap() - 11_000;
    p.event = Event::Wait { timeout_ms: 60_000 };
    for _ in 0..2 {
        HistoryAccess(&f.service)
            .admit(
                &f.settings,
                &hook,
                HistoryRequest::Prepare(None),
                end(),
                |h| {
                    let ctx = h.call()?;
                    let delay = ctx.history_idle(&hook, end(), || panic!())?;
                    assert!(matches!(delay, Continue(ms) if ms == Duration::from_millis(250)));
                    hooks::drive::reserve(ctx)?.abandon();
                    let pin = &ctx.pins.as_ref().unwrap().1;
                    let id = ctx
                        .book
                        .wait(pin, receipts::WaitKind::Idle, end(), None)
                        .unwrap();
                    ctx.book.cancel(pin, &id).unwrap();
                    Ok(object! {})
                },
            )
            .unwrap();
    }
}
