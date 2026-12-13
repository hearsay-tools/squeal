use squeal_daemon::receipts::{Authority, Error, Pin, Route};
use squeal_daemon::scratch::Scratch;
use squeal_daemon::writer::{Writers, snapshot};
use squeal_hooks::{Generation, Harness, Hook};
use squeal_store::StoreKind;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::sync::Barrier;
use std::thread;
use std::time::{Duration, Instant};

type Book = Authority<String, u32>;

fn fixture() -> (tempfile::TempDir, Scratch, Writers, Route) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git init -q"])
            .current_dir(&root)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let route = Route {
        server: "a".repeat(32),
        root: root.to_str().unwrap().to_owned(),
        registration: "b".repeat(32),
    };
    (tmp, scratch, writers, route)
}

fn consumer(session: &str) -> Hook<Generation> {
    Hook {
        harness: Harness::Pi,
        session: session.into(),
        agent: "main".into(),
        action: Generation(format!("g{}", "1".repeat(32))),
    }
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(10)
}

#[test]
fn retirement_fences_each_dropped_ticket_and_closes_the_gate_to_late_submissions() {
    let (_tmp, scratch, writers, route) = fixture();
    let book = Book::new(route.clone(), &writers);
    let pin = book.enroll(consumer("one")).unwrap();
    let lease = book.reserve(&pin, deadline()).unwrap();
    let id = book.prepare(lease, "shown".to_owned()).unwrap();
    let (permit, shown) = book.vote(&pin, &id, true).unwrap().unwrap();
    let delayed = book.enroll(consumer("delayed")).unwrap();
    let lease = book.reserve(&delayed, deadline()).unwrap();
    let pending = book.prepare(lease, "late".to_owned()).unwrap();
    let (late, _) = book.vote(&delayed, &pending, true).unwrap().unwrap();
    assert!(book.fence().is_err());
    let cut = Barrier::new(2);
    thread::scope(|s| {
        s.spawn(|| {
            cut.wait();
            cut.wait();
            for kind in StoreKind::ALL {
                assert!(matches!(
                    book.submit(&late, kind, |tx| {
                        tx.execute("INSERT INTO meta VALUES('late','stale')", [])
                    }),
                    Err(Error::Stale)
                ));
            }
        });
        for kind in StoreKind::ALL {
            let shown = shown.clone();
            drop(
                book.submit(&permit, kind, move |tx| {
                    tx.execute("INSERT INTO meta VALUES('accepted',?)", [&shown])
                })
                .unwrap(),
            );
        }
        assert!(matches!(book.vote(&pin, &id, true), Err(Error::Stale)));
        assert!(matches!(
            book.submit(&permit, StoreKind::Main, |_| Ok(())),
            Err(Error::Stale)
        ));
        cut.wait();
        book.retire();
        book.fence().unwrap();
        let mut next = route;
        next.registration = "c".repeat(32);
        let successor = Book::new(next, &writers);
        let fresh = successor.enroll(consumer("one")).unwrap();
        assert!(matches!(
            successor.vote(&fresh, &id, true),
            Err(Error::Stale)
        ));
        assert!(matches!(
            successor.submit(&late, StoreKind::Main, |_| Ok(())),
            Err(Error::Stale)
        ));
        cut.wait();
    });
    for kind in StoreKind::ALL {
        let value: String = snapshot(&scratch, kind, |tx| {
            tx.query_row("SELECT value FROM meta WHERE key='accepted'", [], |row| {
                row.get(0)
            })
        })
        .unwrap();
        assert_eq!(value, "shown");
        let stats = writers.writer(kind).stats();
        assert_eq!((stats.commits, stats.fences, stats.submitted), (1, 1, 2));
    }
    writers.close().unwrap();
}

#[test]
fn exact_report_survives_eof_but_not_rejection_or_same_clock_replacement() {
    let (_tmp, scratch, writers, route) = fixture();
    let book = Book::new(route.clone(), &writers);
    let a = book.enroll(consumer("a")).unwrap();
    let b = book.enroll(consumer("b")).unwrap();
    let held = |pin: &Pin, text: &str| {
        book.prepare(book.reserve(pin, deadline()).unwrap(), text.to_owned())
            .unwrap()
    };
    let first = held(&a, "failure A");
    let second = held(&b, "failure B");
    assert!(matches!(book.reserve(&a, deadline()), Err(Error::Busy)));
    assert!(matches!(book.vote(&a, &second, true), Err(Error::Stale)));
    assert!(matches!(book.vote(&b, &first, false), Err(Error::Stale)));
    // The preparing connection goes away. A later operation resolves anew.
    drop(b);
    let b = book.resolve(&route, &consumer("b")).unwrap();
    let (lease, shown) = book.vote(&b, &second, true).unwrap().unwrap();
    assert_eq!(shown, "failure B");
    assert!(matches!(book.reserve(&b, deadline()), Err(Error::Busy)));
    book.release(lease).unwrap();
    assert!(book.vote(&a, &first, false).unwrap().is_none());
    let next = held(&a, "failure A");
    assert!(first != next);
    assert!(matches!(book.vote(&a, &first, true), Err(Error::Stale)));
    let mut replacement = consumer("a");
    replacement.action = Generation(format!("g{}", "2".repeat(32)));
    assert!(matches!(book.enroll(replacement.clone()), Err(Error::Busy)));
    book.revoke(&a).unwrap();
    book.drain().unwrap();
    let current = book.enroll(replacement).unwrap();
    let replacement_report = held(&current, "successor");
    assert!(matches!(
        book.vote(&current, &next, true),
        Err(Error::Stale)
    ));
    assert!(matches!(
        book.vote(&a, &replacement_report, true),
        Err(Error::Stale)
    ));
    assert!(matches!(book.revoke(&a), Err(Error::Stale)));
    assert!(matches!(
        book.resolve(&route, &consumer("a")),
        Err(Error::Stale)
    ));
    // A held report excludes only preparation, never a waiting Stop record.
    drop(
        book.synchronize(&current, deadline(), |tx| {
            tx.execute("INSERT INTO meta VALUES('waiting','yes')", [])
        })
        .unwrap(),
    );
    book.drain().unwrap();
    let waiting: String = snapshot(&scratch, StoreKind::Main, |tx| {
        tx.query_row("SELECT value FROM meta WHERE key='waiting'", [], |r| {
            r.get(0)
        })
    })
    .unwrap();
    assert_eq!(waiting, "yes");
    assert!(
        book.vote(&current, &replacement_report, false)
            .unwrap()
            .is_none()
    );
    writers.close().unwrap();
}

#[test]
fn every_route_and_consumer_component_is_pinned() {
    let (_tmp, _scratch, writers, route) = fixture();
    let book = Book::new(route.clone(), &writers);
    let who = consumer("session");
    let pin = book.enroll(who.clone()).unwrap();
    let id = book
        .prepare(book.reserve(&pin, deadline()).unwrap(), "held".into())
        .unwrap();
    for wrong in [
        Route {
            server: "d".repeat(32),
            ..route.clone()
        },
        Route {
            registration: "e".repeat(32),
            ..route.clone()
        },
        Route {
            root: format!("{}/.", route.root),
            ..route.clone()
        },
    ] {
        assert!(matches!(book.resolve(&wrong, &who), Err(Error::Stale)));
        let other = Book::new(wrong, &writers);
        let fresh = other.enroll(who.clone()).unwrap();
        assert!(matches!(other.vote(&fresh, &id, true), Err(Error::Stale)));
        assert!(matches!(book.vote(&fresh, &id, true), Err(Error::Stale)));
    }
    for wrong in [
        consumer("other"),
        Hook {
            agent: "child".into(),
            ..who.clone()
        },
        Hook {
            harness: Harness::OpenCode,
            ..who.clone()
        },
        Hook {
            action: Generation(format!("g{}", "3".repeat(32))),
            ..who.clone()
        },
    ] {
        assert!(matches!(book.resolve(&route, &wrong), Err(Error::Stale)));
    }
    assert!(book.vote(&pin, &id, true).unwrap().is_some());
    writers.close().unwrap();
}

#[path = "receipts/waits.rs"]
mod waits;

#[path = "receipts/races.rs"]
mod races;
