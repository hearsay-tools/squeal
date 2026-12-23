use super::*;
use crate::{consumers::Key, context, hook_presence, ledger, lifecycle, waiter_lock};
use squeal_keys::{digest::sha256_hex, files::worktree_id};
use squeal_text::daemon::{Daemon, StartMark};

fn start() -> Hook<Lifecycle> {
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some("startup".into()),
            },
        },
    }
}

fn key(settings: &Settings) -> Key {
    Key::new(&worktree_id(settings.root.to_str().unwrap()), "s", "main").unwrap()
}

fn seed(f: &Fixture, private: bool) -> Result<LifecycleReply, Refusal> {
    let s = &f.service;
    let settings = &f.settings;
    let by = end();
    if private {
        // The fixture owns exclusive lifetime and never binds a listener.
        lifecycle::open_inactive(
            &s.lifecycle,
            &mut waiter_lock::Offline(&s.scratch),
            settings,
            &start(),
            by,
            |at| hook_presence::History::private(&s.scratch, &settings.root, &f._guard, at, by),
        )
    } else {
        let reply = s.dispatch(checked_request(s, settings, start()), by)?;
        Ok(LifecycleReply::decode(&reply).unwrap())
    }
}

fn beat(f: &Fixture, at: i64) -> writer::Ticket<usize> {
    let socket = f
        .service
        .scratch
        .socket()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let root = f.settings.root.to_str().unwrap().to_owned();
    f.service.writers[0]
        .submit(Job::new(worktree_id(&root), Priority::Edit, move |tx| {
            let id = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
            tx.execute(
                "UPDATE worktrees SET daemon_socket=?, daemon_version='v', daemon_started_at=1,
            daemon_heartbeat_at=?, daemon_heartbeat_interval_ms=30000 WHERE id=?",
                (&socket, at, id),
            )
        }))
        .unwrap()
}

fn committed_beat(mut ticket: writer::Ticket<usize>) {
    wait(|| match ticket.poll() {
        None => false,
        Some(writer::Completion::Committed(1)) => true,
        _ => panic!("expected one heartbeat"),
    });
}

#[test]
fn a_late_beat_seeds_grace_but_a_queued_change_rolls_back_the_whole_open() {
    for private in [true, false] {
        let f = Fixture::new();
        let s = &f.service;
        let key = key(&f.settings);
        committed_beat(beat(&f, 42));
        let LifecycleReply::Opened(g) = seed(&f, private).unwrap() else {
            panic!("first seed")
        };
        let prior = || {
            writer::snapshot(&s.scratch, StoreKind::Main, |tx| {
                let pin = key.resolve(tx)?.unwrap();
                assert!(pin.generation() == &g);
                let owed = context::owed(tx, &pin)?.unwrap();
                assert!(owed.primer);
                let Some(Daemon::Down(h)) = owed.seed.header.daemon else {
                    panic!("no live engine")
                };
                assert_eq!(h.since, Some(42.));
                assert_eq!(h.starting_since, Some(pin.registered_at() as f64));
                assert_eq!(h.start_mark, Some(StartMark::Spawn));
                assert!(h.heartbeat_late.is_none() && h.died.is_none());
                pin.turn_stamp(tx)
            })
            .unwrap()
        };
        let stamp = prior();
        // Insert a new (still late) beat ahead of Open in the same FIFO.
        // It is invisible to every pre-submit check, including after drain.
        let release = f.stall();
        let change = beat(&f, 43);
        let before = s.writers[0].stats().submitted;
        thread::scope(|scope| {
            let opening = scope.spawn(|| seed(&f, private));
            wait(|| s.writers[0].stats().submitted > before);
            release.send(()).unwrap();
            committed_beat(change);
            assert!(matches!(opening.join().unwrap(), Err(Refusal::Failed)));
        });
        assert!(prior() == stamp);
        // A stored fresh beat cannot be used to mint a down view, either.
        committed_beat(beat(&f, hooks::now().unwrap()));
        assert!(matches!(seed(&f, private), Err(Refusal::Unavailable)));
        assert!(prior() == stamp);
    }
}

/// 032-546: a session start got Busy, and with it no engine, when another
/// worktree of the clone was starting or changing at that moment.
#[test]
fn a_start_waits_for_another_worktrees_start_and_change() {
    let f = Fixture::new();
    let s = &f.service;
    let other = std::ffi::OsString::from("/another/worktree");
    let after = |release: &(dyn Fn() + Sync), start: &dyn Fn()| {
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(100));
                release();
            });
            start();
        });
    };
    assert!(
        s.registry
            .lock()
            .unwrap()
            .reserve_start(&other, None)
            .is_ok()
    );
    after(
        &|| s.registry.lock().unwrap().release_starting(&other),
        &|| assert!(matches!(seed(&f, false), Ok(LifecycleReply::Opened(_)))),
    );
    let register = || Request::Register {
        settings: f.settings.clone(),
        replace: None,
    };
    s.registry.lock().unwrap().begin_change(end()).unwrap();
    after(&|| s.registry.lock().unwrap().release_change(), &|| {
        assert!(s.dispatch(register(), end()).is_ok())
    });
    // One that never settles still answers at the caller's deadline. The last
    // sleep can end after it on a loaded host, which then says Unavailable.
    s.registry.lock().unwrap().begin_change(end()).unwrap();
    let by = Instant::now() + Duration::from_millis(100);
    let reply = s.dispatch(register(), by);
    assert!(matches!(reply, Err(Refusal::Busy | Refusal::Unavailable)));
    assert!(Instant::now() < by + Duration::from_secs(5));
    s.registry.lock().unwrap().release_change();
}

/// 032-546: another worktree's start moves the mark of every binding while
/// this one's Preflight reads. The first Conflict is not the answer.
#[test]
fn a_preflight_reads_again_after_another_worktrees_start() {
    let f = Fixture::new();
    let s = &f.service;
    let preflight = || Request::Native {
        settings: f.settings.clone(),
        op: Operation::Preflight,
        hook: prepare("main", None),
    };
    assert!(s.dispatch(preflight(), end()).is_ok());
    let Some(hooks::Active::History(binding)) = s.registry.lock().unwrap().bindings().pop() else {
        panic!("a preflight leaves its binding");
    };
    lifecycle::PIN_ENTER.set(Some(Box::new(move || {
        binding
            .changes
            .fetch_add(1, std::sync::atomic::Ordering::Release);
    })));
    assert!(s.dispatch(preflight(), end()).is_ok());
    assert!(lifecycle::PIN_ENTER.take().is_none());
}

#[test]
fn stop_arriving_during_peer_drain_prevents_the_seed_submission() {
    let f = Fixture::new();
    let s = &f.service;
    let g = open(s, &f.settings);
    let key = key(&f.settings);
    let digest = sha256_hex(&[
        s.scratch.clone_id().as_bytes(),
        b"\0",
        key.identity().worktree_id.as_bytes(),
    ]);
    let path = s
        .scratch
        .socket()
        .unwrap()
        .with_file_name(format!("stop-{digest}.json"));
    let mark = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    fs::write(mark.path(), r#"{"at":1,"untilStart":true,"tree":null}"#).unwrap();
    let result = history(s, &f.settings, &prepare("main", Some(g.clone())), |ctx| {
        let (_, pin) = ctx.pins.as_ref().unwrap();
        let (release, lease) = stall_lint(ctx);
        thread::scope(|scope| {
            let opening = scope.spawn(|| seed(&f, false));
            wait(|| ctx.book.current(pin) == Err(receipts::Error::Stale));
            assert_eq!(ctx.book.release(lease), Err(receipts::Error::Stale));
            assert_eq!(
                s.register(f.settings.clone(), None, end()),
                Err(Refusal::Busy)
            );
            let _stop = mark.persist_noclobber(&path).unwrap();
            release.send(()).unwrap();
            let outcome = opening.join().unwrap();
            fs::remove_file(&path).unwrap();
            assert!(matches!(outcome, Err(Refusal::Unavailable)));
        });
        epoch(ctx)
    });
    assert_eq!(result, Err(Refusal::Conflict));
    writer::snapshot(&s.scratch, StoreKind::Main, |tx| {
        let pin = key.resolve(tx)?.unwrap();
        assert!(pin.generation() == &g);
        assert!(!context::owed(tx, &pin)?.unwrap().primer);
        Ok(())
    })
    .unwrap();
}

#[test]
fn existing_history_refuses_open_under_different_literal_settings() {
    let f = Fixture::new();
    let s = &f.service;
    history(s, &f.settings, &prepare("main", None), epoch).unwrap();
    let mut settings = f.settings.clone();
    settings.home.push(".");
    assert_eq!(
        s.dispatch(checked_request(s, &settings, start()), end()),
        Err(Refusal::Conflict)
    );
    assert!(
        writer::snapshot(&s.scratch, StoreKind::Main, |tx| key(&f.settings)
            .resolve(tx))
        .unwrap()
        .is_none()
    );
}
