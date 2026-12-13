use super::*;
use crate::{receipts, writer};
use squeal_hooks::{
    Action, Event, Generation, Harness, Hook, Lifecycle, LifecycleReply, Origin, Prepare,
};

fn open(s: &Service, settings: &Settings) -> squeal_hooks::Generation {
    let hook = Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some("resume".into()),
            },
        },
    };
    let v = s
        .dispatch(
            Request::HookOpen {
                settings: settings.clone(),
                hook,
            },
            end(),
        )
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
    s.expire_consumers(at, end()).unwrap();
    assert_eq!(waiter_lock::state(&s.scratch, &key).unwrap(), State::Absent);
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
