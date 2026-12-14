//! Capture before launch checks. Neither the real socket nor private lifetime
//! may replace the observation with a later, more convenient one.
use super::*;
use OpenTarget::{Engine, Inactive};
use socket::OpenCheck;

fn attempt(
    scratch: &Scratch,
    settings: &Settings,
    server: Option<&socket::Pong>,
    target: OpenTarget<'_>,
    prior: &OpenPrior,
    source: &str,
) -> Result<LifecycleReply, Refusal> {
    let (selected, result) = open_seeded(
        scratch,
        settings,
        server,
        OpenCheck::new(target, prior.clone()),
        start("main", source),
        by(),
    )
    .unwrap();
    if let Some(server) = server {
        assert_eq!(selected.as_ref(), Some(server));
    }
    result
}

#[test]
fn private_absence_survives_preflight_but_not_open_end_or_an_arriving_engine() {
    if crate::isolate_handoff() {
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let scratch = d.scratch.clone();
    d.shutdown();
    let settings = settings(&root);
    let absent = || {
        let prior = OpenPrior::observe(&scratch, &settings, &start("main", "resume")).unwrap();
        assert!(matches!(prior, OpenPrior::Absent(..)));
        let hook = event(
            "main",
            None,
            Event::Start {
                source: Some("resume".into()),
            },
        );
        assert!(matches!(
            private(&scratch, &root).prelude(Operation::Preflight, hook, &CANCELLED),
            Ok((true, None))
        ));
        prior
    };
    let original = absent();
    let g = seed(&scratch, &root, "main");
    let d = Daemon::start(&root);
    call(
        &d,
        Request::HookLifecycle {
            root: root.clone(),
            hook: Hook {
                action: Lifecycle::EndSession {
                    generation: Some(g),
                },
                ..start("main", "resume")
            },
        },
    )
    .unwrap();
    assert!(lookup(&d, &root, "main").is_none());
    d.shutdown();
    let run = |prior| {
        attempt(
            &scratch,
            &settings,
            None,
            Inactive { history: None },
            prior,
            "resume",
        )
    };
    assert!(matches!(run(&original), Err(Refusal::Conflict)));
    let current = absent();
    // First service contact can occur at Open. It must compare the private
    // observation, even if a fresh Preflight would also return null.
    let d = Daemon::start(&root);
    assert!(matches!(run(&original), Err(Refusal::Conflict)));
    let a = register(&d, &root);
    assert!(matches!(run(&current), Err(Refusal::Conflict)));
    assert!(lookup(&d, &root, "main").is_none());
    call(
        &d,
        Request::Unregister {
            root: root.clone(),
            registration: a,
        },
    )
    .unwrap();
    let (Some(pin), Ok(LifecycleReply::Opened(g))) = open_seeded(
        &scratch,
        &settings,
        None,
        OpenCheck::new(Inactive { history: None }, current),
        start("main", "resume"),
        by(),
    )
    .unwrap() else {
        panic!("expected a first peer")
    };
    assert_eq!(pin.incarnation, d.server);
    assert!(unpaid(&scratch, &root, &g));
    d.shutdown();
}

#[test]
fn identical_settings_do_not_authorize_another_engine_or_consumer() {
    if crate::isolate_handoff() {
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let scratch = d.scratch.clone();
    let settings = settings(&root);
    let server = socket::ping(&scratch, by()).unwrap();
    let first = register(&d, &root);
    let g = open(&d, &root, start("main", "startup"));
    let original = OpenPrior::observe(&scratch, &settings, &start("main", "resume")).unwrap();
    let Reply::Prelude {
        stamp: Some(stamp), ..
    } = send(
        &d,
        settings.clone(),
        Operation::EnginePreflight(first.clone()),
        event(
            "main",
            None,
            Event::Start {
                source: Some("resume".into()),
            },
        ),
    )
    .unwrap()
    else {
        panic!()
    };
    assert!(matches!(&original, OpenPrior::Present(p) if p == &stamp));
    let run = |id, source| {
        attempt(
            &scratch,
            &settings,
            Some(&server),
            Engine(id),
            &original,
            source,
        )
    };
    call(
        &d,
        Request::Unregister {
            root: root.clone(),
            registration: first.clone(),
        },
    )
    .unwrap();
    assert!(matches!(run(&first, "resume"), Err(Refusal::Conflict)));
    let next = register(&d, &root);
    assert_ne!(first, next);
    assert!(matches!(run(&first, "compact"), Err(Refusal::Conflict)));
    assert!(matches!(run(&first, "resume"), Err(Refusal::Conflict)));
    assert!(run(&next, "compact").unwrap() == LifecycleReply::Kept(g.clone()));
    let mut stale = stamp;
    stale.turn += 1;
    assert!(matches!(
        attempt(
            &scratch,
            &settings,
            Some(&server),
            Engine(&next),
            &OpenPrior::Present(stale),
            "resume"
        ),
        Err(Refusal::Conflict)
    ));
    assert!(unpaid(&scratch, &root, &g));
    let LifecycleReply::Opened(replacement) = run(&next, "resume").unwrap() else {
        panic!()
    };
    assert!(g != replacement);
    assert!(matches!(run(&next, "compact"), Err(Refusal::Conflict)));
    assert!(matches!(run(&next, "resume"), Err(Refusal::Conflict)));
    d.shutdown();
    let offline = |prior| {
        attempt(
            &scratch,
            &settings,
            None,
            Inactive { history: None },
            prior,
            "compact",
        )
    };
    assert!(matches!(offline(&original), Err(Refusal::Conflict)));
    let current = OpenPrior::observe(&scratch, &settings, &start("main", "compact")).unwrap();
    assert!(offline(&current).unwrap() == LifecycleReply::Kept(replacement.clone()));
    assert!(unpaid(&scratch, &root, &replacement));
}

#[test]
fn a_named_peer_epoch_is_not_interchangeable_with_an_unbound_open() {
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let settings = settings(&root);
    let server = socket::ping(&d.scratch, by()).unwrap();
    let g = open(&d, &root, start("main", "resume"));
    let Reply::Hook {
        route: Route::History(epoch),
        reply: HookReply::Answer {
            report: Some(report),
            ..
        },
    } = send(
        &d,
        settings.clone(),
        Operation::Admit {
            engine: None,
            prior: Prior::Paired,
        },
        paired(g.clone()),
    )
    .unwrap()
    else {
        panic!("expected a held offer")
    };
    let vote = Hook {
        action: Action::Verdict {
            report,
            accepted: false,
        },
        ..paired(g.clone())
    };
    send(
        &d,
        settings.clone(),
        Operation::Control {
            epoch: epoch.clone(),
        },
        vote,
    )
    .unwrap();
    let prior = OpenPrior::observe(&d.scratch, &settings, &start("main", "compact")).unwrap();
    let run = |epoch: &str| {
        attempt(
            &d.scratch,
            &settings,
            Some(&server),
            Inactive {
                history: Some(epoch),
            },
            &prior,
            "compact",
        )
    };
    assert!(matches!(
        run(&format!("h{}", "0".repeat(32))),
        Err(Refusal::Conflict)
    ));
    assert!(run(&epoch).unwrap() == LifecycleReply::Kept(g.clone()));
    let registration = register(&d, &root);
    call(
        &d,
        Request::Unregister {
            root: root.clone(),
            registration,
        },
    )
    .unwrap();
    assert!(matches!(run(&epoch), Err(Refusal::Conflict)));
    assert!(unpaid(&d.scratch, &root, &g));
    d.shutdown();
}
