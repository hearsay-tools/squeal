//! 032-383 (decision 20370, 011 C9, 032 D15): a history-only clone has one
//! 60 s idle period, counted from the last real use of its last History, with
//! the retirement fence inside it. Every other emptiness (startup, a failed
//! replacement, an Active retirement) keeps the separate `EMPTY` window.
//! Injected clocks through `tick(now)`; no wall-clock race.
use super::*;
use crate::service::intake::Cut;
use crate::socket::Intent;
use std::sync::mpsc;

const IDLE: Duration = Duration::from_secs(60);

fn stopping(s: &Service) -> bool {
    s.registry.lock().unwrap().stopping
}

/// History bindings only: `bindings()` also lists engines.
pub(super) fn histories(s: &Service) -> usize {
    let bindings = s.registry.lock().unwrap().bindings();
    bindings
        .iter()
        .filter(|b| matches!(b, hooks::Active::History(_)))
        .count()
}

/// One admitted Prepare. Returns the instant just after it, never earlier
/// than the slot's last use.
fn used(s: &Service, settings: &Settings) -> Instant {
    history(s, settings, &prepare("main", None), epoch).unwrap();
    Instant::now()
}

/// Red before the repair: the first tick past the last use closed History,
/// then `candidates` started a second `EMPTY` (60 + 60 = 120 s, 032-374 Q4).
#[test]
fn the_last_history_exits_one_idle_period_after_its_last_use() {
    let f = Fixture::new();
    let s = &f.service;
    let last = used(s, &f.settings);
    s.tick(last + IDLE - Duration::from_secs(1));
    assert_eq!((histories(s), stopping(s)), (1, false));
    s.tick(last + IDLE);
    assert_eq!((histories(s), stopping(s)), (0, true));
    assert!(s.registry.lock().unwrap().drained());
    // Stopping admits nothing: a later hook respawns a process.
    assert_eq!(
        history(s, &f.settings, &prepare("main", None), epoch),
        Err(Refusal::Unavailable)
    );
}

/// Inspection (Stats, consumer expiry, a refused conflicting call) never moves the
/// last use; an admitted hook does.
#[test]
fn inspection_does_not_defer_the_exit_and_real_use_does() {
    let f = Fixture::new();
    let s = &f.service;
    let first = used(s, &f.settings);
    thread::sleep(Duration::from_millis(50));
    s.stats();
    s.expire_consumers(hooks::now().unwrap(), end()).unwrap();
    let mut changed = f.settings.clone();
    changed.env.insert("OTHER".into(), "1".into());
    assert_eq!(
        history(s, &changed, &prepare("main", None), epoch),
        Err(Refusal::Conflict)
    );
    s.tick(first + IDLE);
    assert!(stopping(s), "inspection deferred the idle exit");

    let f = Fixture::new();
    let s = &f.service;
    let first = used(s, &f.settings);
    thread::sleep(Duration::from_millis(50));
    let second = used(s, &f.settings);
    s.tick(first + IDLE);
    assert_eq!((histories(s), stopping(s)), (1, false));
    s.tick(second + IDLE);
    assert!(stopping(s));
}

/// Several roots: each History keeps its own clock; only the last exits.
#[test]
fn only_the_last_of_several_histories_ends_the_clone() {
    let f = Fixture::new();
    let s = &f.service;
    let linked = peer(&f, "linked");
    let early = used(s, &linked);
    thread::sleep(Duration::from_millis(50));
    let late = used(s, &f.settings);
    s.tick(early + IDLE);
    assert_eq!((histories(s), stopping(s)), (1, false));
    s.tick(late + IDLE);
    assert_eq!((histories(s), stopping(s)), (0, true));
}

/// At Ready the clone owns the intent before it reserves a slot (032-369).
#[test]
fn a_pending_start_outlives_both_history_and_empty_expiry() {
    let f = Fixture::new();
    let s = &f.service;
    let linked = peer(&f, "linked");
    let last = used(s, &linked);
    let root = f.settings.root.as_os_str();
    s.registry.lock().unwrap().publish_intents([root]);
    s.tick(last + IDLE);
    assert_eq!((histories(s), stopping(s)), (0, false));
    s.tick(last + IDLE + IDLE);
    assert!(!stopping(s));
    f.register();
    s.registry.lock().unwrap().settle_intent(root);
    assert!(!stopping(s));
}

/// A live sibling engine keeps the clone. Its later retirement is not a
/// history expiry: it gets the ordinary `EMPTY` window, not an immediate exit.
#[test]
fn a_sibling_engine_keeps_the_clone_and_its_retirement_keeps_its_window() {
    let f = Fixture::new();
    let s = &f.service;
    let sibling = peer(&f, "sibling");
    let id = s.register(sibling.clone(), None, end()).unwrap()["registration"]
        .as_str()
        .unwrap()
        .to_owned();
    let last = used(s, &f.settings);
    s.tick(last + IDLE);
    assert_eq!((histories(s), stopping(s)), (0, false));
    assert_eq!(s.stats()["roots"][0]["phase"], "active");
    s.unregister(&sibling.root, &id, end()).unwrap();
    let at = Instant::now();
    s.tick(at);
    assert!(!stopping(s), "an Active retirement ended the clone at once");
    s.tick(at + IDLE - Duration::from_secs(1));
    assert!(!stopping(s));
    s.tick(at + IDLE);
    assert!(stopping(s));
}

/// Startup with no roots and a History replaced by an engine are not an
/// idle History: neither exits early.
#[test]
fn startup_and_replacement_keep_their_own_windows() {
    let f = Fixture::new();
    let s = &f.service;
    let at = Instant::now();
    s.tick(at);
    s.tick(at + IDLE - Duration::from_secs(1));
    assert!(!stopping(s));
    s.tick(at + IDLE);
    assert!(stopping(s));

    let f = Fixture::new();
    let s = &f.service;
    let last = used(s, &f.settings);
    f.register();
    s.tick(last + IDLE);
    assert_eq!((histories(s), stopping(s)), (0, false));
    assert_eq!(s.stats()["roots"][0]["phase"], "active");
}

/// A pending start (an intent's own `Starting`, 032 D16) keeps the clone
/// while another root's History expires beside it.
#[test]
fn a_pending_start_keeps_the_clone_when_another_history_expires() {
    let f = Fixture::new();
    let s = &f.service;
    let linked = peer(&f, "linked");
    let last = used(s, &linked);
    let mut hook = prepare("main", None);
    if let Action::Prepare(p) = &mut hook.action {
        p.event = Event::Start { source: None };
    }
    let intent = Intent::for_test(f.settings.clone(), hook, Instant::now());
    let seen = std::sync::Mutex::new(None);
    let started = s.start_intent_cut(intent, &|cut| {
        if cut == Cut::Reserved {
            s.tick(last + IDLE);
            *seen.lock().unwrap() = Some((histories(s), stopping(s)));
        }
    });
    assert_eq!(*seen.lock().unwrap(), Some((0, false)));
    assert!(started.is_ok(), "{started:?}");
    assert!(!stopping(s));
}

/// An accepted write at the cut settles before the exit; nothing new is
/// accepted after it. Red if the exit skipped the fence.
#[test]
fn an_accepted_write_at_the_cut_is_fenced_before_the_exit() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    let (release, rx) = mpsc::sync_channel(1);
    let (enter, entered) = mpsc::sync_channel(1);
    let reply = history(s, &f.settings, &hook, |ctx| {
        let (_, pin) = ctx.pins.as_ref().unwrap();
        let lease = ctx.book.reserve(pin, end()).unwrap();
        drop(
            ctx.book
                .submit(&lease, StoreKind::Lint, move |tx| {
                    enter.send(()).unwrap();
                    rx.recv_timeout(Duration::from_secs(5)).unwrap();
                    tx.execute("INSERT INTO meta VALUES('accepted-383','1')", [])
                })
                .unwrap(),
        );
        entered.recv_timeout(Duration::from_secs(3)).unwrap();
        thread::scope(|scope| {
            let reaper = scope.spawn(|| s.tick(Instant::now() + IDLE));
            wait(|| histories(s) == 0);
            // The slot is closing and its fence waits: no exit yet.
            assert!(!stopping(s));
            assert!(!reaper.is_finished());
            assert!(matches!(
                ctx.book.submit(&lease, StoreKind::Code, |_| Ok(())),
                Err(receipts::Error::Stale)
            ));
            release.send(()).unwrap();
            reaper.join().unwrap();
        });
        assert!(stopping(s));
        epoch(ctx)
    });
    // Its own slot is gone: the in-flight call cannot publish afterwards.
    assert!(reply.is_err(), "{reply:?}");
    writer::snapshot(&s.scratch, StoreKind::Lint, |tx| {
        let v: String =
            tx.query_row("SELECT value FROM meta WHERE key='accepted-383'", [], |r| {
                r.get(0)
            })?;
        assert_eq!(v, "1");
        Ok(())
    })
    .unwrap();
}

/// Admission and the empty decision share one lock. A History admitted for
/// another root while the last one fences keeps the clone (and the same root
/// is Busy meanwhile); after the exit nothing is admitted into the map.
#[test]
fn admission_during_the_fence_keeps_the_clone_and_none_follows_the_exit() {
    let f = Fixture::new();
    let s = &f.service;
    let linked = peer(&f, "linked");
    let hook = prepare("main", Some(open(s, &f.settings)));
    let (release, rx) = mpsc::sync_channel(1);
    let (enter, entered) = mpsc::sync_channel(1);
    history(s, &f.settings, &hook, |ctx| {
        let (_, pin) = ctx.pins.as_ref().unwrap();
        let lease = ctx.book.reserve(pin, end()).unwrap();
        drop(
            ctx.book
                .submit(&lease, StoreKind::Lint, move |_| {
                    enter.send(()).unwrap();
                    rx.recv_timeout(Duration::from_secs(5)).unwrap();
                    Ok(())
                })
                .unwrap(),
        );
        epoch(ctx)
    })
    .unwrap();
    entered.recv_timeout(Duration::from_secs(3)).unwrap();
    thread::scope(|scope| {
        let reaper = scope.spawn(|| s.tick(Instant::now() + IDLE));
        wait(|| histories(s) == 0);
        assert_eq!(
            history(s, &f.settings, &prepare("main", None), epoch),
            Err(Refusal::Busy)
        );
        used(s, &linked);
        release.send(()).unwrap();
        reaper.join().unwrap();
    });
    assert_eq!((histories(s), stopping(s)), (1, false));

    // The other order: the exit first, then the admission.
    let f = Fixture::new();
    let s = &f.service;
    let linked = peer(&f, "linked");
    let last = used(s, &f.settings);
    s.tick(last + IDLE);
    assert!(stopping(s));
    assert_eq!(
        history(s, &linked, &prepare("main", None), epoch),
        Err(Refusal::Unavailable)
    );
    assert_eq!(histories(s), 0);
    assert_eq!(s.register(linked, None, end()), Err(Refusal::Unavailable));
}

/// A failed idle fence is counted and quarantined, and fails the service,
/// as before: never a clean exit.
#[test]
fn a_failed_idle_fence_quarantines_and_fails() {
    let mut f = Fixture::new();
    let s = &f.service;
    let last = used(s, &f.settings);
    f.writers.take().unwrap().close().unwrap();
    s.tick(last + IDLE);
    let r = s.registry.lock().unwrap();
    assert!(r.failed && r.stopping);
    assert!(r.drained());
    drop(r);
    assert_eq!(
        s.stats()["cleanupFailureDetails"]["historyFence"]["count"],
        1
    );
}
