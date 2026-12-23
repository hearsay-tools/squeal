//! Stop admission across supervisor revocation, cleanup and release.
use super::*;

pub(super) fn sibling(f: &Fixture) -> (Settings, String) {
    let mut peer = f.settings.clone();
    repo::git(
        &peer.root,
        &["worktree", "add", "-q", "--detach", "../peer"],
    );
    peer.root = peer.root.parent().unwrap().join("peer");
    let registration = f.service.register(peer.clone(), None, end()).unwrap();
    (peer, registration["registration"].as_str().unwrap().into())
}

#[test]
fn unregister_waits_for_sibling_expiry_before_retiring_its_exact_engine() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let root = &f.settings.root;
    let (peer, other) = sibling(&f);
    let g = open(s, &peer);
    let engine = s
        .registry
        .lock()
        .unwrap()
        .active(&peer.root, &other, end())
        .unwrap();
    let (_, pin) = restored(s, &engine, g);
    let release = f.stall();
    thread::scope(|scope| {
        let expiry = scope.spawn(|| s.expire_consumers(hooks::now()? + 43_200_001, end()));
        wait(|| engine.book.current(&pin) == Err(receipts::Error::Stale));
        let stop = scope.spawn(|| s.unregister(root, &id, end()));
        wait(|| stop.is_finished() || s.registry.lock().unwrap().expiry_has_waiter());
        let roots = s.stats()["roots"].clone();
        let held = !stop.is_finished() && s.registry.lock().unwrap().expiry_has_waiter();
        release.send(()).unwrap();
        expiry.join().unwrap().unwrap();
        assert!(held);
        assert!(
            roots
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["phase"] == "active")
        );
        assert_eq!(stop.join().unwrap().unwrap()["registration"], id.as_str());
    });
    assert_eq!(s.stats()["roots"][0]["registration"], other.as_str());
    s.unregister(&peer.root, &other, end()).unwrap();
    assert!(s.registry.lock().unwrap().drained());
}

#[test]
fn admission_timeout_does_not_retire_or_renew_the_target() {
    let f = Fixture::new();
    let s = &f.service;
    // No observation while startup is stalled: expiry is exactly 1800 s
    // after last use. A failed stop pin must not move that boundary.
    let release = f.stall();
    let id = f.register();
    let unused = Instant::now();
    let root = &f.settings.root;
    s.registry.lock().unwrap().begin_expiry(end()).unwrap();
    let limit = Instant::now() + Duration::from_millis(40);
    let reply = s.unregister(root, &id, limit);
    let phase = s.stats()["roots"][0]["phase"].clone();
    let stale = s.unregister(root, "obsolete", end());
    let missing = s.unregister(&root.join("missing"), &id, end());
    s.registry.lock().unwrap().release_change();
    let ordinary = s.unregister(root, "obsolete", end());
    s.tick(unused + Duration::from_secs(1800));
    release.send(()).unwrap();
    assert_eq!(reply, Err(Refusal::Unavailable));
    assert_eq!(phase, "active");
    assert_eq!(stale, Err(Refusal::Busy));
    assert_eq!(missing, Err(Refusal::Busy));
    assert_eq!(ordinary, Err(Refusal::Conflict));
    assert_eq!(s.stats()["roots"][0]["phase"], "retiring");
    f.drain();
}

#[test]
fn a_new_reservation_cannot_extend_the_wait() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let root = &f.settings.root;
    s.registry.lock().unwrap().begin_expiry(end()).unwrap();
    thread::scope(|scope| {
        let stop =
            scope.spawn(|| s.unregister(root, &id, Instant::now() + Duration::from_millis(500)));
        wait(|| stop.is_finished() || s.registry.lock().unwrap().expiry_has_waiter());
        {
            let mut r = s.registry.lock().unwrap();
            r.release_change();
            r.begin_expiry(end()).unwrap();
        }
        let result = stop.join().unwrap();
        s.registry.lock().unwrap().release_change();
        assert_eq!(result, Err(Refusal::Busy));
    });
    assert_eq!(s.stats()["roots"][0]["phase"], "active");
}

#[test]
fn a_stop_pin_cannot_transfer_to_a_replacement_even_with_its_new_id() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let root = &f.settings.root;
    let target = s.registry.lock().unwrap().active(root, &id, end()).unwrap();
    let mut next = f.settings.clone();
    next.home = "/".into();
    let replacement = s.register(next, Some(id.clone()), end()).unwrap();
    let new_id = replacement["registration"].as_str().unwrap();
    // Place the replacement between pinning and the under-lock recheck.
    for observed in [id.as_str(), new_id] {
        let mut r = s.registry.lock().unwrap();
        assert!(matches!(
            r.reserve_stop(root, observed, Some(&target), end()),
            Err(Refusal::Conflict)
        ));
    }
    assert_eq!(s.stats()["roots"][0]["phase"], "active");
    s.unregister(root, new_id, end()).unwrap();
}

#[test]
fn shutdown_wakes_a_waiter_without_releasing_the_expiry_fence() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let root = &f.settings.root;
    s.registry.lock().unwrap().begin_expiry(end()).unwrap();
    thread::scope(|scope| {
        let stop = scope.spawn(|| s.unregister(root, &id, end()));
        wait(|| stop.is_finished() || s.registry.lock().unwrap().expiry_has_waiter());
        s.dispatch(Request::Shutdown, end()).unwrap();
        let result = stop.join().unwrap();
        let mut r = s.registry.lock().unwrap();
        let held = r.changing;
        r.release_change();
        drop(r);
        assert!(held);
        assert_eq!(result, Err(Refusal::Unavailable));
    });
    f.drain();
}

#[test]
fn commit_checkout_sweep_and_foreground_lifecycle_never_wait_for_admission() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let mut checkout = f.settings.clone();
    checkout.root = s
        .scratch
        .common_dir()
        .join("squeal/checkouts/commit-example/tree");
    repo::git(
        &f.settings.root,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            checkout.root.to_str().unwrap(),
        ],
    );
    let row = s.register(checkout.clone(), None, end()).unwrap();
    let checkout_id = row["registration"].as_str().unwrap();
    let limit = || Instant::now() + Duration::from_millis(100);
    s.registry.lock().unwrap().begin_expiry(end()).unwrap();
    let sweep = s.unregister(&checkout.root, checkout_id, limit());
    s.registry.lock().unwrap().release_change();
    s.registry.lock().unwrap().begin_change(end()).unwrap();
    let ordinary = s.unregister(&f.settings.root, &id, limit());
    s.registry.lock().unwrap().release_change();
    assert_eq!(sweep, Err(Refusal::Busy));
    assert_eq!(ordinary, Err(Refusal::Busy));
    assert_eq!(s.stats()["roots"].as_array().unwrap().len(), 2);
}

#[test]
fn lost_lint_cleanup_after_main_removal_fails_closed_before_waking_stop() {
    let f = Fixture::new();
    let s = &f.service;
    // Open before registering: expiry has durable evidence, but no receipt
    // to drain. The blocked Lint ticket is the final cleanup itself.
    open(s, &f.settings);
    let id = f.register();
    let root = &f.settings.root;
    let (release, rx) = mpsc::sync_channel(1);
    let (ready, entered) = mpsc::sync_channel(1);
    let lint = &s.writers[2];
    drop(
        lint.submit(Job::new("stall", Priority::Edit, move |_| {
            ready.send(()).unwrap();
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(())
        }))
        .unwrap(),
    );
    entered.recv_timeout(Duration::from_secs(3)).unwrap();
    let before = lint.stats().submitted;
    thread::scope(|scope| {
        let expiry = scope.spawn(|| {
            writer::ANSWER_BY.set(Duration::from_millis(100));
            s.expire_consumers(
                hooks::now()? + 43_200_001,
                Instant::now() + Duration::from_millis(500),
            )
        });
        wait(|| expiry.is_finished() || lint.stats().submitted > before);
        let remaining = writer::snapshot(&s.scratch, StoreKind::Main, |tx| {
            tx.query_row("SELECT count(*) FROM consumers", [], |row| {
                row.get::<_, i64>(0)
            })
        })
        .unwrap();
        let stop = scope.spawn(|| s.unregister(root, &id, end()));
        wait(|| stop.is_finished() || s.registry.lock().unwrap().expiry_has_waiter());
        let waiting = !stop.is_finished() && s.registry.lock().unwrap().changing;
        let result = expiry.join().unwrap();
        let reply = stop.join().unwrap();
        release.send(()).unwrap();
        assert_eq!(remaining, 0);
        assert!(waiting);
        assert_eq!(result, Err(Refusal::Unavailable));
        assert_eq!(reply, Err(Refusal::Unavailable));
    });
    assert!(s.registry.lock().unwrap().failed);
    assert!(s.lifecycle.closed());
    f.drain();
}

#[test]
fn a_stranded_expiry_cannot_consume_the_retirement_budget() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    s.registry.lock().unwrap().begin_expiry(end()).unwrap();
    let result = s.unregister(
        &f.settings.root,
        &id,
        Instant::now() + Duration::from_secs(2),
    );
    s.registry.lock().unwrap().release_change();
    assert_eq!(result, Err(Refusal::Busy));
    assert_eq!(s.stats()["roots"][0]["phase"], "active");
}
