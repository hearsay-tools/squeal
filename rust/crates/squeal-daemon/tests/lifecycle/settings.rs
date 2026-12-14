use super::*;
use socket::Settings;

fn inputs(root: PathBuf) -> Settings {
    Settings {
        root,
        home: "/fixture/./home".into(),
        git: "/tools//git".into(),
        node: "/tools/node".into(),
        bundle: "/bundle/cli".into(),
        env: [
            ("PATH".into(), "/tools::/bin".into()),
            ("X".into(), "λ=1".into()),
        ]
        .into(),
    }
}

fn check(s: &Scratch, settings: &Settings) -> Box<socket::OpenCheck> {
    let prior = lifecycle::OpenPrior::observe(s, settings, &start("startup")).unwrap();
    socket::OpenCheck::new(lifecycle::OpenTarget::Inactive { history: None }, prior)
}

#[test]
fn offline_open_uses_the_same_root_without_a_transferable_server() {
    if crate::isolate_handoff() {
        return;
    }
    let (tmp, scratch) = fixture();
    let settings = inputs(tmp.path().canonicalize().unwrap());
    init(&scratch, &settings.root);
    let result = lifecycle::open_seeded(
        &scratch,
        &settings,
        None,
        check(&scratch, &settings),
        start("resume"),
        deadline(),
    );
    let (None, Ok(LifecycleReply::Opened(g))) = result.unwrap() else {
        panic!("expected private open")
    };
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        let pin = key(&settings.root, "s", "main").resolve(tx)?.unwrap();
        assert!(pin.generation() == &g);
        assert_eq!(pin.read(tx, Slot::RegistrationOwed)?.primer(), Some(false));
        Ok(())
    })
    .unwrap();
    let _guard = acquire(&scratch);
    assert!(!scratch.socket().unwrap().exists());
}

#[test]
fn invalid_inputs_never_reach_either_owner() {
    if crate::isolate_handoff() {
        return;
    }
    struct Count(AtomicUsize);
    impl Handler for Count {
        fn handle(&self, _: Request, _: Instant) -> socket::Reply {
            self.0.fetch_add(1, Ordering::SeqCst);
            Err(Refusal::Unavailable)
        }
    }
    let (tmp, scratch) = fixture();
    let settings = inputs(tmp.path().canonicalize().unwrap());
    let (other, _) = fixture();
    init(&scratch, &settings.root);
    let shared = |s: &Settings, hook| {
        lifecycle::open_seeded(
            &scratch,
            s,
            None,
            check(&scratch, &settings),
            hook,
            deadline(),
        )
    };
    let check = || {
        let mut end = start("startup");
        end.action = Lifecycle::EndSession { generation: None };
        assert!(shared(&settings, end).is_err());
        for harness in [Harness::Pi, Harness::OpenCode] {
            let mut shim = start("startup");
            shim.harness = harness;
            if harness == Harness::OpenCode {
                shim.action = Lifecycle::Open {
                    process: None,
                    origin: Origin::Register,
                };
            }
            assert!(shim.encode().is_ok());
            assert!(shared(&settings, shim).is_err());
        }
        let reject = |s: &Settings| assert!(shared(s, start("startup")).is_err());
        reject(&inputs(other.path().canonicalize().unwrap()));
        let mut invalid = settings.clone();
        invalid.home = "relative".into();
        reject(&invalid);
        let mut large = settings.clone();
        // Fits the raw byte check, but not the common frame after escaping.
        large.env.insert("X".into(), "\n".repeat(128 * 1024).into());
        reject(&large);
        large.env = (0..2049)
            .map(|i| (i.to_string().into(), "".into()))
            .collect();
        reject(&large);
    };
    check();
    let guard = acquire(&scratch);
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let server = Server::bind(&scratch, guard.lifetime_file(), count.clone()).unwrap();
    server.ready();
    check();
    assert_eq!(count.0.load(Ordering::SeqCst), 0);
    let (pin, result) = shared(&settings, start("startup")).unwrap();
    assert_eq!(pin.unwrap().incarnation, server.incarnation());
    assert!(matches!(result, Err(Refusal::Unavailable)));
    assert_eq!(count.0.load(Ordering::SeqCst), 1);
    server.close().unwrap();
}

#[test]
fn live_join_needs_no_engine_and_never_replays_a_lost_reply() {
    lost_reply(false);
}

#[test]
fn native_open_preserves_literal_settings_and_never_replays_a_lost_reply() {
    lost_reply(true);
}

fn lost_reply(native: bool) {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let (send, release) = mpsc::channel();
    let settings = native.then(|| inputs(root.clone()));
    let desk = Arc::new(Desk {
        expected: settings.clone(),
        owner: Owner::new(&scratch, &writers, forget),
        calls: AtomicUsize::new(0),
        release: Mutex::new(release),
    });
    let server = Server::bind(&scratch, guard.lifetime_file(), desk.clone()).unwrap();
    let call = |source, by| {
        if let Some(settings) = &settings {
            let owner = socket::ping(&scratch, by)?;
            let (pin, result) = lifecycle::open_seeded(
                &scratch,
                settings,
                Some(&owner),
                check(&scratch, settings),
                start(source),
                by,
            )?;
            assert_eq!(pin, Some(socket::ping(&scratch, deadline()).unwrap()));
            Ok(result)
        } else {
            lifecycle::call(&scratch, &root, start(source), by, forget, |_, _, _, _| {
                panic!("never take over")
            })
        }
    };
    server.ready();
    let lost = call("startup", Instant::now() + Duration::from_secs(1));
    assert!(
        matches!(lost, Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::UnexpectedEof))
    );
    assert_eq!(desk.calls.load(Ordering::SeqCst), 1);
    send.send(()).unwrap();
    let pin = writer::snapshot(&scratch, StoreKind::Main, |tx| {
        let pin = key(&root, "s", "main").resolve(tx)?.unwrap();
        assert_eq!(pin.read(tx, Slot::RegistrationOwed)?.primer(), Some(true));
        Ok(pin)
    })
    .unwrap();
    let expected = if native {
        LifecycleReply::Kept(pin.generation().clone())
    } else {
        LifecycleReply::Opened(pin.generation().clone())
    };
    assert!(call("compact", deadline()).unwrap().unwrap() == expected);
    assert_eq!(desk.calls.load(Ordering::SeqCst), 2);
    server.close().unwrap();
    writers.close().unwrap();
}
