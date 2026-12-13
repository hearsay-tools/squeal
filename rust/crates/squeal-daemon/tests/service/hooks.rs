use super::*;
use crate::{receipts, writer};
use squeal_hooks::{Harness, Hook, Lifecycle, LifecycleReply, Origin};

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
    let pin = book
        .enroll(Hook {
            harness: Harness::ClaudeCode,
            session: "s".into(),
            agent: "main".into(),
            action: g,
        })
        .unwrap();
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
