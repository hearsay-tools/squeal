use super::*;
use crate::{
    consumers::TurnStamp,
    service::{History, HistoryAccess, HistoryRequest},
    settlement,
    socket::Reply,
};

#[test]
fn a_completed_projection_cannot_survive_even_a_transient_engine() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    let reply = HistoryAccess(s).admit(
        &f.settings,
        &hook,
        HistoryRequest::Prepare(None),
        end(),
        |ctx| {
            assert_eq!(s.stats()["roots"].as_array().unwrap().len(), 0);
            let (_, pin) = ctx.pins.as_ref().unwrap();
            let lease = ctx.book.reserve(pin, end()).unwrap();
            let id = f.register();
            s.unregister(&f.settings.root, &id, end()).unwrap();
            assert_eq!(ctx.book.release(lease), Err(receipts::Error::Stale));
            Ok(object! {})
        },
    );
    assert_eq!(reply, Err(Refusal::Conflict));
}

fn history(
    s: &Service,
    settings: &Settings,
    hook: &Hook,
    run: impl FnOnce(&mut History<'_>) -> Reply,
) -> Reply {
    HistoryAccess(s).admit(settings, hook, HistoryRequest::Prepare(None), end(), run)
}

fn peer(f: &Fixture, name: &str) -> Settings {
    let mut settings = f.settings.clone();
    repo::git(
        &settings.root,
        &["worktree", "add", "-q", "--detach", &format!("../{name}")],
    );
    settings.root = settings.root.parent().unwrap().join(name);
    settings
}

fn epoch(ctx: &mut History<'_>) -> Reply {
    assert_eq!(ctx.env.root(), ctx.settings.root);
    assert!(matches!(ctx.engine(), Err(Refusal::Unavailable)));
    Ok(object! {"epoch"=>ctx.epoch()})
}

#[test]
fn history_is_native_literal_bounded_and_not_a_registration() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", None);
    let id = history(s, &f.settings, &hook, |ctx| {
        assert!(ctx.pins.is_none());
        assert_eq!(ctx.epoch().len(), 33);
        assert!(ctx.epoch().starts_with('h'));
        epoch(ctx)
    })
    .unwrap();
    assert_eq!(history(s, &f.settings, &hook, epoch), Ok(id.clone()));
    assert_eq!(
        s.event(
            &f.settings.root,
            id["epoch"].as_str().unwrap(),
            &hook,
            end(),
            |_, _| panic!()
        ),
        Err(Refusal::NotRegistered)
    );
    assert!(s.stats()["roots"].as_array().unwrap().is_empty());
    assert!(fs::read_dir(&s.temp).unwrap().next().is_none());
    for harness in [Harness::Pi, Harness::OpenCode] {
        let mut shim = hook.clone();
        shim.harness = harness;
        assert_eq!(history(s, &f.settings, &shim, epoch), Err(Refusal::Invalid));
    }
    let mut changed = f.settings.clone();
    changed.home = "/tmp/.".into();
    assert_eq!(history(s, &changed, &hook, epoch), Err(Refusal::Conflict));
    changed = f.settings.clone();
    changed
        .env
        .insert("X".into(), "x".repeat(256 * 1024).into());
    assert_eq!(history(s, &changed, &hook, epoch), Err(Refusal::TooLarge));
    changed = f.settings.clone();
    changed.root.push(".");
    assert_eq!(history(s, &changed, &hook, epoch), Err(Refusal::Invalid));
    let mut wrong = hook.clone();
    wrong.session = "z".repeat(1025).into();
    assert_eq!(
        history(s, &f.settings, &wrong, epoch),
        Err(Refusal::TooLarge)
    );
    let reg = f.register();
    assert_eq!(
        history(s, &f.settings, &hook, epoch),
        Err(Refusal::Conflict)
    );
    assert_eq!(reg, f.register());
}

#[test]
fn bounded_history_does_not_consume_engine_capacity_and_expires() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", None);
    for i in 0..registry::ROOTS {
        history(s, &peer(&f, &format!("peer-{i}")), &hook, epoch).unwrap();
    }
    assert_eq!(history(s, &f.settings, &hook, epoch), Err(Refusal::Busy));
    assert!(s.stats()["roots"].as_array().unwrap().is_empty());
    let id = f.register();
    assert_eq!(s.stats()["roots"].as_array().unwrap().len(), 1);
    s.unregister(&f.settings.root, &id, end()).unwrap();
    // 032-383: a live sibling keeps the clone past the last History's idle
    // exit, so the expired slots can be bound again.
    let sibling = peer(&f, "sibling");
    s.register(sibling, None, end()).unwrap();
    s.tick(Instant::now() + Duration::from_secs(61));
    assert!(!s.registry.lock().unwrap().stopping);
    assert!(idle::histories(s) == 0);
    history(s, &f.settings, &hook, epoch).unwrap();
}

#[test]
fn a_bound_vote_requires_the_exact_epoch_settings_and_live_token() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    let mut offered = None;
    let id = history(s, &f.settings, &hook, |ctx| {
        let (c, pin) = ctx.pins.as_ref().unwrap();
        let lease = ctx.book.reserve(pin, end()).unwrap();
        offered = Some(ctx.book.offer(lease, settlement::Bundle::new(c)).unwrap());
        epoch(ctx)
    })
    .unwrap();
    let original = id["epoch"].as_str().unwrap();
    let report = offered.unwrap();
    let vote = Hook {
        action: Action::Verdict {
            report: report.clone(),
            accepted: true,
        },
        ..hook.clone()
    };
    let attempt = |settings, expected| {
        HistoryAccess(s).admit(
            settings,
            &vote,
            HistoryRequest::Bound(expected),
            end(),
            |history| {
                let ctx = history.call()?;
                let (_, pin) = ctx.pins.as_ref().unwrap();
                let settled = ctx
                    .book
                    .verdict(pin, &report, true, hooks::now()?, end())
                    .map_err(|_| Refusal::Conflict)?
                    .unwrap();
                ctx.advance(settled.pin)?;
                epoch(history)
            },
        )
    };
    let mut changed = f.settings.clone();
    changed.env.insert("CI".into(), "true".into());
    assert_eq!(attempt(&changed, original), Err(Refusal::Conflict));
    assert_eq!(attempt(&f.settings, "wrong"), Err(Refusal::Conflict));
    assert_eq!(attempt(&f.settings, original), Ok(id.clone()));
    assert_eq!(attempt(&f.settings, original), Err(Refusal::Conflict));
    // 032-383: a live sibling keeps the clone past the idle exit.
    s.register(peer(&f, "sibling"), None, end()).unwrap();
    s.tick(Instant::now() + Duration::from_secs(61));
    assert!(!s.registry.lock().unwrap().stopping);
    assert_eq!(attempt(&f.settings, original), Err(Refusal::Conflict));
    // The sibling's engine is the only binding left.
    assert_eq!(idle::histories(s), 0);
    assert_ne!(history(s, &f.settings, &hook, epoch).unwrap(), id);
    assert_eq!(attempt(&f.settings, original), Err(Refusal::Conflict));
}

#[test]
fn checked_admission_rejects_an_old_durable_turn_and_an_inflight_writer() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    let checked = |stamp: &TurnStamp| {
        HistoryAccess(s).admit(
            &f.settings,
            &hook,
            HistoryRequest::Prepare(Some(stamp)),
            end(),
            epoch,
        )
    };
    history(s, &f.settings, &hook, |history| {
        let (c, _) = history.pins.as_ref().unwrap();
        let stamp = writer::snapshot(&s.scratch, StoreKind::Main, |tx| c.turn_stamp(tx)).unwrap();
        assert_eq!(checked(&stamp), epoch(history));
        let ctx = history.call()?;
        let (c, p) = ctx.pins.as_ref().unwrap();
        let writing = ctx.book.writing(p, None, true, end()).unwrap();
        assert_eq!(checked(&stamp), Err(Refusal::Busy));
        writing.finish(false).unwrap();
        let next = ctx
            .book
            .immediate(p, c, settlement::Action::ResetPrompt, end(), |_| Ok(true))
            .unwrap();
        ctx.advance(next)?;
        assert_eq!(checked(&stamp), Err(Refusal::Conflict));
        epoch(history)
    })
    .unwrap();
}

#[test]
fn history_consumer_expiry_and_missing_pin_use_the_same_change_fence() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", None);
    assert_eq!(
        history(s, &f.settings, &hook, |ctx| {
            assert!(ctx.pins.is_none());
            open(s, &f.settings);
            epoch(ctx)
        }),
        Err(Refusal::Conflict)
    );
    assert_eq!(
        history(s, &f.settings, &hook, |ctx| {
            let (c, p) = ctx.pins.as_ref().unwrap();
            s.expire_consumers(hooks::now()? + 43_200_001, end())?;
            assert_eq!(ctx.book.current(p), Err(receipts::Error::Stale));
            assert!(!writer::snapshot(&s.scratch, StoreKind::Main, |tx| c.current(tx)).unwrap());
            epoch(ctx)
        }),
        Err(Refusal::Conflict)
    );
}

#[test]
fn failed_history_fence_quarantines_even_before_engine_start() {
    let mut f = Fixture::new();
    let s = &f.service;
    history(s, &f.settings, &prepare("main", None), epoch).unwrap();
    f.writers.take().unwrap().close().unwrap();
    assert_eq!(
        s.register(f.settings.clone(), None, end()),
        Err(Refusal::Unavailable)
    );
    assert!(s.registry.lock().unwrap().failed);
    assert!(s.registry.lock().unwrap().drained());
    assert!(s.stats()["roots"].as_array().unwrap().is_empty());
    assert_eq!(
        history(s, &f.settings, &prepare("main", None), epoch),
        Err(Refusal::Unavailable)
    );
}

#[path = "history_races.rs"]
mod races;

#[path = "history_idle.rs"]
mod idle;

#[test]
fn kept_history_requires_the_exact_paired_generation() {
    let f = Fixture::new();
    let s = &f.service;
    let mut hook = prepare("main", Some(open(s, &f.settings)));
    let Action::Prepare(mut p) = hook.action else {
        unreachable!()
    };
    p.event = Event::Start {
        source: Some("compact".into()),
    };
    hook.action = Action::PrepareKept(p);
    history(s, &f.settings, &hook, epoch).unwrap();
    open(s, &f.settings);
    assert_eq!(
        history(s, &f.settings, &hook, epoch),
        Err(Refusal::Conflict)
    );
}

#[path = "history_private.rs"]
mod private;

#[path = "history_presence.rs"]
mod presence;

#[path = "native_calls.rs"]
mod native_calls;
