//! Pause a submitted side ticket, not the registry. Check both orders of the
//! race: the accepted ticket is fenced, while the next enqueue is rejected.
use super::*;

fn stall_lint(ctx: &History<'_>) -> (mpsc::SyncSender<()>, receipts::Reservation) {
    let (_, pin) = ctx.pins.as_ref().unwrap();
    let lease = ctx.book.reserve(pin, end()).unwrap();
    let (release, rx) = mpsc::sync_channel(1);
    let (ready, entered) = mpsc::sync_channel(1);
    drop(
        ctx.book
            .submit(&lease, StoreKind::Lint, move |tx| {
                ready.send(()).unwrap();
                rx.recv_timeout(Duration::from_secs(5)).unwrap();
                tx.execute("INSERT INTO meta VALUES('admitted','1')", [])
            })
            .unwrap(),
    );
    entered.recv_timeout(Duration::from_secs(3)).unwrap();
    (release, lease)
}

fn committed(s: &Service) {
    writer::snapshot(&s.scratch, StoreKind::Lint, |tx| {
        assert_eq!(
            tx.query_row("SELECT value FROM meta WHERE key='admitted'", [], |r| {
                r.get::<_, String>(0)
            })?,
            "1"
        );
        Ok(())
    })
    .unwrap();
}

#[test]
fn engine_arrival_closes_history_before_draining_all_three_fifos() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    let reply = history(s, &f.settings, &hook, |ctx| {
        let (_, pin) = ctx.pins.as_ref().unwrap();
        let (release, lease) = stall_lint(ctx);
        thread::scope(|scope| {
            let start = scope.spawn(|| f.register());
            wait(|| ctx.book.current(pin) == Err(receipts::Error::Stale));
            assert!(matches!(
                ctx.book.submit(&lease, StoreKind::Code, |_| Ok(())),
                Err(receipts::Error::Stale)
            ));
            assert_eq!(history(s, &f.settings, &hook, epoch), Err(Refusal::Busy));
            assert_eq!(
                s.register(f.settings.clone(), None, end()),
                Err(Refusal::Busy)
            );
            // A hook waits for that engine instead of finding no worktree (032-996).
            assert_eq!(s.stats()["roots"][0]["phase"], "starting");
            assert!(!start.is_finished());
            release.send(()).unwrap();
            let id = start.join().unwrap();
            assert_eq!(s.stats()["roots"][0]["registration"], id.as_str());
        });
        committed(s);
        epoch(ctx)
    });
    assert_eq!(reply, Err(Refusal::Conflict));
}

#[test]
fn shutdown_of_a_peer_closes_history_and_joins_its_pending_drain() {
    let f = Fixture::new();
    let s = &f.service;
    let linked = peer(&f, "linked");
    f.register();
    let hook = prepare("main", Some(open(s, &linked)));
    let reply = history(s, &linked, &hook, |ctx| {
        let (release, lease) = stall_lint(ctx);
        s.dispatch(Request::Shutdown, end())?;
        assert_eq!(ctx.book.release(lease), Err(receipts::Error::Stale));
        thread::scope(|scope| {
            let before = s.writers[2].stats().submitted;
            let drain = scope.spawn(|| f.drain());
            wait(|| s.writers[2].stats().submitted > before);
            assert!(!s.registry.lock().unwrap().drained());
            assert!(!drain.is_finished());
            release.send(()).unwrap();
            drain.join().unwrap();
        });
        committed(s);
        epoch(ctx)
    });
    assert_eq!(reply, Err(Refusal::Unavailable));
    assert!(!s.registry.lock().unwrap().failed);
}

#[test]
fn linked_session_sweep_revokes_history_before_cleanup_and_spares_other_sessions() {
    let f = Fixture::new();
    let s = &f.service;
    let linked = peer(&f, "linked");
    f.register();
    let hook = prepare("main", Some(open(s, &linked)));
    let mut other = prepare("main", None);
    other.session = "other".into();
    s.dispatch(
        checked_request(
            s,
            &linked,
            Hook {
                action: Lifecycle::Open {
                    process: None,
                    origin: Origin::Start {
                        source: Some("resume".into()),
                    },
                },
                harness: other.harness,
                session: other.session.clone(),
                agent: other.agent.clone(),
            },
        ),
        end(),
    )
    .unwrap();
    history(s, &linked, &other, |kept| {
        let (_, current) = kept.pins.as_ref().unwrap();
        let reply = history(s, &linked, &hook, |ctx| {
            let (c, pin) = ctx.pins.as_ref().unwrap();
            let (release, lease) = stall_lint(ctx);
            thread::scope(|scope| {
                let sweep = scope.spawn(|| open(s, &f.settings));
                wait(|| ctx.book.current(pin) == Err(receipts::Error::Stale));
                assert_eq!(ctx.book.release(lease), Err(receipts::Error::Stale));
                assert_eq!(history(s, &linked, &hook, epoch), Err(Refusal::Busy));
                assert!(writer::snapshot(&s.scratch, StoreKind::Main, |tx| c.current(tx)).unwrap());
                assert!(!sweep.is_finished());
                release.send(()).unwrap();
                sweep.join().unwrap();
            });
            assert!(!writer::snapshot(&s.scratch, StoreKind::Main, |tx| c.current(tx)).unwrap());
            committed(s);
            epoch(ctx)
        });
        assert_eq!(reply, Err(Refusal::Conflict));
        assert!(kept.book.current(current).is_ok());
        epoch(kept)
    })
    .unwrap();
}

#[test]
fn paused_offer_cannot_publish_to_the_successor_book() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    // 032-383: a live sibling keeps the clone past the idle exit.
    s.register(super::peer(&f, "sibling"), None, end()).unwrap();
    let reply = history(s, &f.settings, &hook, |ctx| {
        let (c, pin) = ctx.pins.as_ref().unwrap();
        let lease = ctx.book.reserve(pin, end()).unwrap();
        let bundle = settlement::Bundle::new(c);
        s.tick(Instant::now() + Duration::from_secs(61));
        assert!(!s.registry.lock().unwrap().stopping);
        let next = history(s, &f.settings, &hook, epoch)?;
        assert_ne!(next["epoch"], ctx.epoch());
        assert!(matches!(
            ctx.book.offer(lease, bundle),
            Err(settlement::Error::Stale)
        ));
        Ok(next)
    });
    assert_eq!(reply, Err(Refusal::Conflict));
}

#[test]
fn a_foreign_turn_or_replaced_generation_cannot_restore_history() {
    let f = Fixture::new();
    let s = &f.service;
    let old = open(s, &f.settings);
    let first = prepare("main", Some(old.clone()));
    let mut stamp = None;
    history(s, &f.settings, &first, |ctx| {
        let (c, _) = ctx.pins.as_ref().unwrap();
        stamp =
            Some(writer::snapshot(ctx.scratch, StoreKind::Main, |tx| c.turn_stamp(tx)).unwrap());
        epoch(ctx)
    })
    .unwrap();
    let fresh = open(s, &f.settings);
    assert!(old != fresh);
    let mut wrong = prepare("main", Some(fresh));
    wrong.harness = Harness::Codex;
    for hook in [first, wrong] {
        assert_eq!(
            history(s, &f.settings, &hook, |_| panic!("wrong requester")),
            Err(Refusal::Conflict)
        );
    }
    let stamp = stamp.unwrap();
    for agent in ["main", "missing"] {
        assert_eq!(
            HistoryAccess(s).admit(
                &f.settings,
                &prepare(agent, None),
                HistoryRequest::Prepare(Some(&stamp)),
                end(),
                |_| panic!("wrong generation")
            ),
            Err(Refusal::Conflict)
        );
    }
}

#[path = "lifecycle_seed_races.rs"]
mod seed;
