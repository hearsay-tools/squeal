//! 032-384 r1: a pinned History Open is a use under its own reservation, and
//! a JS host's tag 10 end takes only its exact generation.
use super::*;
use crate::{consumers::Key, socket::Request, writer};
use squeal_hooks::Generation;
use squeal_store::StoreKind;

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

fn key(f: &Fixture, harness: Harness) -> Key {
    let wt = squeal_store::layout::worktree_id_of_real_path(f.settings.root.to_str().unwrap());
    Key::new(&wt, harness.name(), "main").unwrap()
}

fn current(f: &Fixture, harness: Harness) -> Option<Generation> {
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        Ok(key(f, harness).resolve(tx)?.map(|p| p.generation().clone()))
    })
    .unwrap()
}

fn end(f: &Fixture, harness: Harness, action: Lifecycle) -> Result<LifecycleReply> {
    let hook = Hook {
        harness,
        session: harness.name().into(),
        agent: "main".into(),
        action,
    };
    let request = Request::HookLifecycle {
        root: f.settings.root.clone(),
        hook,
    };
    let value = f.service.dispatch(request, super::end())?;
    Ok(LifecycleReply::decode(&value).unwrap())
}

/// Tag 10 for Pi and OpenCode, ending a session and (OpenCode) a consumer:
/// a null generation is invalid and a stale one a conflict, and neither
/// touches the live consumer; only the exact generation ends it.
#[test]
fn js_tag_10_ends_need_the_exact_generation() {
    type End = fn(Option<Generation>) -> Lifecycle;
    let session: End = |generation| Lifecycle::EndSession { generation };
    let consumer: End = |generation| Lifecycle::EndConsumer { generation };
    for (harness, action) in [
        (Harness::Pi, session),
        (Harness::OpenCode, session),
        (Harness::OpenCode, consumer),
    ] {
        let f = Fixture::new();
        f.hold();
        let epoch = history(&f.bind(BindPhase::Open));
        let stale = opened(f.open(harness, &epoch));
        let g = opened(f.open(harness, &epoch));
        assert!(stale != g);
        assert!(current(&f, harness) == Some(g.clone()));
        assert!(matches!(
            end(&f, harness, action(None)),
            Err(Refusal::Invalid)
        ));
        assert!(current(&f, harness) == Some(g.clone()), "{harness:?}");
        let refused = end(&f, harness, action(Some(stale)));
        assert!(matches!(refused, Err(Refusal::Conflict)), "{harness:?}");
        assert!(current(&f, harness) == Some(g.clone()), "{harness:?}");
        let ended = end(&f, harness, action(Some(g)));
        assert!(matches!(ended, Ok(LifecycleReply::Ended(1))), "{harness:?}");
        assert!(current(&f, harness).is_none(), "{harness:?}");
    }
}

/// Shell harnesses keep the null end on tag 10.
#[test]
fn a_shell_null_end_is_unchanged() {
    let f = Fixture::new();
    let null = Lifecycle::EndSession { generation: None };
    assert!(!matches!(
        end(&f, Harness::ClaudeCode, null),
        Err(Refusal::Invalid)
    ));
}
