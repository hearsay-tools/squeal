//! 032-384 r1: a pinned History Open is a use under its own reservation.
use super::*;
use squeal_hooks::Generation;

fn alive(f: &Fixture, epoch: &str) -> bool {
    let bindings = f.service.registry.lock().unwrap().bindings();
    bindings
        .iter()
        .any(|b| matches!(b, Active::History(h) if h.epoch() == epoch))
}

fn opened(reply: Reply) -> Generation {
    let value = reply.unwrap();
    let Ok(LifecycleReply::Opened(g)) = LifecycleReply::decode(&value) else {
        panic!("{value:?}")
    };
    g
}

/// A valid Open at the old last use plus a minute's eve, then a reaper tick
/// right after it returns (an injected clock at that old use plus 60 s): the
/// Open was already counted, so the binding stays. A full idle minute after
/// the Open does retire it.
#[test]
fn a_pinned_history_open_is_a_use_before_any_reaper_tick() {
    let f = Fixture::new();
    f.hold();
    let epoch = history(&f.bind(BindPhase::Open));
    // The binding's last use is no later than this.
    let bound = Instant::now();
    let stale = bound + Duration::from_secs(60);
    super::super::cut::OPENED.set(Some(Box::new(move |s: &Service| s.tick(stale))));
    opened(f.open(Harness::Pi, &epoch));
    assert!(super::super::cut::OPENED.take().is_none(), "the cut ran");
    assert!(alive(&f, &epoch), "a tick right after the Open reaped it");
    f.service.tick(stale);
    assert!(alive(&f, &epoch));
    f.service.tick(Instant::now() + Duration::from_secs(61));
    assert!(!alive(&f, &epoch));
}
