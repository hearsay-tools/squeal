use super::*;
use squeal_daemon::{consumers::Slot, lifecycle::open_seeded, scratch::Scratch};
use squeal_keys::digest::sha256_hex;
use squeal_text::daemon::Daemon as View;

pub(super) fn assert_first_grace(d: &Daemon, root: &Path, first: &Generation) {
    writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
        let pin = key(root, "main").resolve(tx)?.unwrap();
        assert!(pin.generation() == first);
        let debt = context::owed(tx, &pin)?.unwrap();
        let Some(View::Down(h)) = debt.seed.header.daemon else {
            panic!("a Ready peer is not this engine")
        };
        assert_eq!(h.starting_since, Some(pin.registered_at() as f64));
        assert!(debt.primer);
        Ok(())
    })
    .unwrap();
}

#[test]
fn first_arrival_opens_on_the_selected_peer_but_never_on_a_successor_or_offline() {
    if crate::isolate_handoff() {
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let scratch = Scratch::initialize(&root).unwrap();
    let settings = settings(&root);
    let run = |expected| {
        open_seeded(
            &scratch,
            &settings,
            expected,
            check(&scratch, &settings, &start("main", "startup"), None),
            start("main", "startup"),
            by(),
        )
    };
    assert!(OpenPrior::observe(&scratch, &settings, &start("main", "startup")).is_err());
    assert!(!squeal_daemon::consumers::has_store(&scratch).unwrap());

    let d = Daemon::start(&root);
    let (Some(pin), Ok(LifecycleReply::Opened(g))) = run(None).unwrap() else {
        panic!("expected first peer")
    };
    assert_eq!(pin.incarnation, d.server);
    assert_first_grace(&d, &root, &g);
    let mut invalid = pin.clone();
    invalid.lifecycle = socket::Lifecycle::Starting;
    assert!(run(Some(&invalid)).is_err());
    assert!(lookup(&d, &root, "main").unwrap().generation() == &g);
    d.shutdown();
    assert!(run(Some(&pin)).is_err());
    let next = Daemon::start(&root);
    assert!(run(Some(&pin)).is_err());
    assert!(lookup(&next, &root, "main").unwrap().generation() == &g);
    next.shutdown();
}

#[test]
fn until_start_is_seeded_by_both_owners_and_kept_after_the_stop_disappears() {
    if crate::isolate_handoff() {
        return;
    }
    for peer in [false, true] {
        let tmp = repo();
        let root = tmp.path().join("repo").canonicalize().unwrap();
        git(&root, &["worktree", "add", "-q", "--detach", "../linked"]);
        let linked = root.parent().unwrap().join("linked");
        let d = Daemon::init(&root);
        let s = d.scratch.clone();
        let server = if peer {
            register(&d, &root);
            Some(d)
        } else {
            d.shutdown();
            None
        };
        let expected = server.as_ref().map(|_| socket::ping(&s, by()).unwrap());
        let key = key(&linked, "main");
        let digest = sha256_hex(&[
            s.clone_id().as_bytes(),
            b"\0",
            key.identity().worktree_id.as_bytes(),
        ]);
        let path = s
            .socket()
            .unwrap()
            .with_file_name(format!("stop-{digest}.json"));
        let mark = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
        fs::write(mark.path(), r#"{"at":1,"untilStart":true,"tree":null}"#).unwrap();
        let mark = mark.persist_noclobber(&path).unwrap();
        let run = |source| {
            let (selected, reply) = open_seeded(
                &s,
                &settings(&linked),
                expected.as_ref(),
                check(&s, &settings(&linked), &start("main", source), None),
                start("main", source),
                by(),
            )
            .unwrap();
            assert_eq!(selected, expected);
            reply.unwrap()
        };
        let LifecycleReply::Opened(g) = run("startup") else {
            panic!("expected Opened")
        };
        let check = || {
            writer::snapshot(&s, StoreKind::Main, |tx| {
                let pin = key.resolve(tx)?.unwrap();
                assert!(pin.generation() == &g);
                let debt = context::owed(tx, &pin)?.unwrap();
                assert!(debt.primer);
                let Some(View::Down(h)) = debt.seed.header.daemon else {
                    panic!("inactive root")
                };
                assert!(h.stopped && h.until_start);
                assert!(h.starting_since.is_none() && h.start_mark.is_none());
                let liveness = pin.read(tx, Slot::Liveness)?;
                assert_eq!(liveness.stored().unwrap()["state"], "stopped by request");
                Ok(())
            })
            .unwrap()
        };
        check();
        mark.try_lock().unwrap();
        fs::remove_file(path).unwrap();
        assert!(run("compact") == LifecycleReply::Kept(g.clone()));
        check();
        if let Some(d) = server {
            assert_eq!(d.call("stats", &[])["roots"].as_array().unwrap().len(), 1);
            d.shutdown();
        } else {
            assert!(!s.socket().unwrap().exists());
        }
    }
}
