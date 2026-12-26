use super::*;
use crate::{receipts, writer};
use squeal_hooks::{
    Action, Event, Generation, Harness, Hook, Lifecycle, LifecycleReply, Origin, Prepare,
};

fn checked_request(s: &Service, settings: &Settings, hook: Hook<Lifecycle>) -> Request {
    use crate::{
        lifecycle::{OpenPrior, OpenTarget},
        socket::OpenCheck,
    };
    let prior = OpenPrior::observe(&s.scratch, settings, &hook).unwrap();
    let engine = s
        .registry
        .lock()
        .unwrap()
        .engine(&settings.root, end())
        .unwrap();
    let target = engine
        .as_ref()
        .map_or(OpenTarget::Inactive { history: None }, |e| {
            OpenTarget::Engine(e.handle.incarnation())
        });
    Request::HookOpen {
        settings: settings.clone(),
        hook,
        check: OpenCheck::new(target, prior),
    }
}

fn open(s: &Service, settings: &Settings) -> squeal_hooks::Generation {
    resume(s, settings, Harness::ClaudeCode, "s")
}

fn resume(s: &Service, settings: &Settings, harness: Harness, session: &str) -> Generation {
    let hook = Hook {
        harness,
        session: session.into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some("resume".into()),
            },
        },
    };
    let v = s
        .dispatch(checked_request(s, settings, hook), end())
        .unwrap();
    let LifecycleReply::Opened(g) = LifecycleReply::decode(&v).unwrap() else {
        panic!("open");
    };
    g
}

#[test]
fn accepted_side_ticket_survives_reply_loss_and_blocks_replacement() {
    let f = Fixture::new();
    let s = &f.service;
    let g = open(s, &f.settings);
    let id = f.register();
    let engine = s
        .registry
        .lock()
        .unwrap()
        .engine(&f.settings.root, end())
        .unwrap()
        .unwrap();
    let book = &engine.book;
    let (_, pin) = restored(s, &engine, g);
    let lease = book.reserve(&pin, end()).unwrap();
    let (release, rx) = mpsc::sync_channel(1);
    let (enter, entered) = mpsc::sync_channel(1);
    drop(
        book.submit(&lease, StoreKind::Lint, move |tx| {
            enter.send(()).unwrap();
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
            tx.execute("INSERT INTO meta VALUES('accepted','1')", [])
        })
        .unwrap(),
    );
    entered.recv_timeout(Duration::from_secs(3)).unwrap();
    thread::scope(|scope| {
        let mut settings = f.settings.clone();
        settings.home = "/".into();
        let replacement = scope.spawn(|| s.register(settings, Some(id), end()));
        wait(|| s.stats()["roots"][0]["phase"] == "retiring");
        assert!(matches!(
            book.submit(&lease, StoreKind::Code, |_| Ok(())),
            Err(receipts::Error::Stale)
        ));
        assert!(!replacement.is_finished());
        release.send(()).unwrap();
        replacement.join().unwrap().unwrap();
    });
    writer::snapshot(&s.scratch, StoreKind::Lint, |tx| {
        assert_eq!(
            tx.query_row("SELECT value FROM meta WHERE key='accepted'", [], |r| {
                r.get::<_, String>(0)
            })?,
            "1"
        );
        Ok(())
    })
    .unwrap();
}

#[test]
fn expiry_requires_free_waiter_evidence_unless_past_hard_limit() {
    use crate::waiter_lock::{self, State};
    let f = Fixture::new();
    let s = &f.service;
    f.register();
    let g = open(s, &f.settings);
    let engine = s
        .registry
        .lock()
        .unwrap()
        .engine(&f.settings.root, end())
        .unwrap()
        .unwrap();
    let (key, p) = restored(s, &engine, g);
    let at = hooks::now().unwrap() + 601_000;
    s.expire_consumers(at, end()).unwrap();
    assert!(engine.book.current(&p).is_ok());
    let lock = waiter_lock::acquire(&s.scratch, &key).unwrap().unwrap();
    s.expire_consumers(at, end()).unwrap();
    assert!(engine.book.current(&p).is_ok());
    drop(lock);
    // A process that another test starts holds a copy of the lock until its exec.
    wait(|| {
        s.expire_consumers(at, end()).unwrap();
        waiter_lock::state(&s.scratch, &key).unwrap() == State::Absent
    });
    assert_eq!(engine.book.current(&p), Err(receipts::Error::Stale));
    writer::snapshot(&s.scratch, StoreKind::Main, |tx| {
        assert!(key.resolve(tx)?.is_none());
        Ok(())
    })
    .unwrap();
    let g = open(s, &f.settings);
    let (_, p) = restored(s, &engine, g);
    s.expire_consumers(at + 43_200_000, end()).unwrap();
    assert_eq!(engine.book.current(&p), Err(receipts::Error::Stale));
}

fn prepare(agent: &str, generation: Option<Generation>) -> Hook {
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: agent.into(),
        action: Action::Prepare(Box::new(Prepare {
            generation,
            started_ms: 1,
            process: None,
            command: "sq".into(),
            skill: None,
            event: Event::Prompt { interactive: true },
        })),
    }
}
fn restored(
    s: &Service,
    e: &hooks::Engine,
    g: Generation,
) -> (crate::consumers::Key, receipts::Pin) {
    let mut pins = None;
    s.event(
        &e.settings.root,
        e.handle.incarnation(),
        &prepare("main", Some(g.clone())),
        end(),
        |ctx, _| {
            let (c, p) = ctx.pins.as_ref().unwrap();
            assert!(c.generation() == &g);
            assert!(ctx.settings == &e.settings);
            assert_eq!(ctx.env.root(), e.settings.root);
            assert_eq!(ctx.env.temp(), e.handle.temp());
            ctx.presence()?;
            pins = Some((c.key().clone(), p.clone()));
            Ok(squeal_hooks::Reply::Miss)
        },
    )
    .unwrap();
    pins.unwrap()
}

#[path = "driver.rs"]
mod driver;

#[test]
fn unproven_lifecycle_write_closes_service_before_reuse() {
    let f = Fixture::new();
    let s = &f.service;
    let g = open(s, &f.settings);
    let release = f.stall();
    let before = s.writers[0].stats().submitted;
    writer::ANSWER_BY.set(Duration::from_millis(100));
    let outcome = s.dispatch(
        Request::HookLifecycle {
            root: f.settings.root.clone(),
            hook: Hook {
                harness: Harness::ClaudeCode,
                session: "s".into(),
                agent: "main".into(),
                action: Lifecycle::EndSession {
                    generation: Some(g),
                },
            },
        },
        Instant::now() + Duration::from_millis(250),
    );
    release.send(()).unwrap();
    assert_eq!(outcome, Err(Refusal::Unavailable));
    assert!(s.writers[0].stats().submitted > before);
    assert!(s.registry.lock().unwrap().failed);
    assert_eq!(
        s.register(f.settings.clone(), None, end()),
        Err(Refusal::Unavailable)
    );
}

#[test]
fn no_restore_or_replacement_while_a_consumer_is_being_reseeded() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let g = open(s, &f.settings);
    let engine = s
        .registry
        .lock()
        .unwrap()
        .engine(&f.settings.root, end())
        .unwrap()
        .unwrap();
    let (_, p) = restored(s, &engine, g.clone());
    let release = f.stall();
    thread::scope(|scope| {
        let renewal = scope.spawn(|| open(s, &f.settings));
        wait(|| engine.book.current(&p) == Err(receipts::Error::Stale));
        // It waits for the renewal, but not beyond its own deadline.
        let by = Instant::now() + Duration::from_millis(100);
        let hook = prepare("main", None);
        let early = s.event(&f.settings.root, &id, &hook, by, |_, _| {
            panic!("would enroll predecessor")
        });
        assert!(early.is_err());
        let mut next = f.settings.clone();
        next.home = "/".into();
        assert_eq!(
            s.register(next, Some(id.clone()), end()),
            Err(Refusal::Busy)
        );
        assert_eq!(
            s.unregister(&f.settings.root, &id, end()),
            Err(Refusal::Busy)
        );
        assert_eq!(s.stats()["roots"][0]["registration"], id.as_str());
        release.send(()).unwrap();
        let fresh = renewal.join().unwrap();
        assert!(fresh != g);
        restored(s, &engine, fresh);
        assert_eq!(engine.book.current(&p), Err(receipts::Error::Stale));
    });
}

#[test]
fn stale_observation_does_not_authorize_live_presence() {
    let f = Fixture::new();
    let id = f.register();
    let s = &f.service;
    let engine = s
        .registry
        .lock()
        .unwrap()
        .engine(&f.settings.root, end())
        .unwrap()
        .unwrap();
    wait(|| engine.handle.last().is_ok());
    engine.handle.look_older(Duration::from_secs(60));
    let result = s.event(
        &f.settings.root,
        &id,
        &prepare("main", None),
        end(),
        |ctx, _| {
            ctx.presence()?;
            Ok(squeal_hooks::Reply::Miss)
        },
    );
    assert_eq!(result, Err(Refusal::Unavailable));
}

#[test]
fn lost_receipt_fence_quarantines_even_after_successful_engine_exit() {
    let mut f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let engine = s
        .registry
        .lock()
        .unwrap()
        .active(&f.settings.root, &id, end())
        .unwrap();
    // Inject loss after the engine's own main-store fence, before the
    // supervisor fences the three receipt queues. Never reuse this slot.
    engine.stop();
    assert!(!engine.handle.retire(end()).unwrap().failed);
    f.writers.take().unwrap().close().unwrap();
    s.tick(Instant::now());
    assert!(s.registry.lock().unwrap().failed);
    assert_eq!(s.stats()["roots"][0]["phase"], "quarantined");
    assert_eq!(
        s.register(f.settings.clone(), None, end()),
        Err(Refusal::Unavailable)
    );
}

#[path = "history.rs"]
mod history;

#[path = "prelude.rs"]
mod prelude;

#[test]
fn legacy_session_no_longer_blocks_expiry_or_resume() {
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let scratch = Scratch::ensure_live(&root).unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let wt = squeal_keys::files::worktree_id(root.to_str().unwrap());
    let main = crate::consumers::Key::new(&wt, "same", "main").unwrap();
    let evidence = r#"{"same\nline\nbreak":"0.1.812"}"#;
    {
        Writers::open(&scratch).unwrap().close().unwrap();
        let db = rusqlite::Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
        db.execute(
            "INSERT INTO consumers VALUES (?, 'same', 'main', 1, 2, NULL),
                                          ('linked', 'same', ?, 10, 11, 12)",
            [wt.as_str(), "line\nbreak"],
        )
        .unwrap();
        db.execute(
            "INSERT INTO consumer_views VALUES ('linked','same',?,1,'fail','F',11)",
            ["line\nbreak"],
        )
        .unwrap();
        db.execute(
            "INSERT INTO meta VALUES ('consumer-version:linked',?)",
            [evidence],
        )
        .unwrap();
    }
    let f = Fixture::start(tmp, scratch, guard);
    let s = &f.service;
    let preserved = |tx: &rusqlite::Transaction<'_>| {
        assert!(main.resolve(tx)?.is_none());
        let mut rows = tx.prepare(
            "SELECT 1 FROM consumers JOIN consumer_views USING(worktree_id,session_id,agent_id)
             WHERE worktree_id='linked' AND session_id='same' AND agent_id=?
               AND last_delivered_at=12 AND told_at=11",
        )?;
        assert!(rows.exists(["line\nbreak"])?);
        let raw: String = tx.query_one(
            "SELECT value FROM meta WHERE key='consumer-version:linked'",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(raw, evidence);
        assert!(main.session_keys(tx)?.is_empty());
        Ok(())
    };
    writer::snapshot(&s.scratch, StoreKind::Main, preserved).unwrap();
    f.register();
    s.expire_consumers(hooks::now().unwrap(), end()).unwrap();
    let generation = resume(s, &f.settings, Harness::Codex, "same");
    writer::snapshot(&s.scratch, StoreKind::Main, |tx| {
        assert!(main.resolve(tx)?.unwrap().generation() == &generation);
        Ok(())
    })
    .unwrap();
    s.expire_consumers(hooks::now().unwrap(), end()).unwrap();
    let hook = Hook {
        harness: Harness::Codex,
        session: "same".into(),
        agent: "main".into(),
        action: Lifecycle::EndSession {
            generation: Some(generation),
        },
    };
    s.dispatch(Request::HookLifecycle { root, hook }, end())
        .unwrap();
    writer::snapshot(&s.scratch, StoreKind::Main, preserved).unwrap();
}

#[path = "stop_expiry.rs"]
mod stop_expiry;

#[path = "session_use.rs"]
mod session_use;
