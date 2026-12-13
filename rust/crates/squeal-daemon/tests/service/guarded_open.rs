use super::*;
use crate::{
    consumers::Key,
    lifecycle::{
        OpenPrior,
        OpenTarget::{self, Engine, Inactive},
    },
    writer,
};
use squeal_hooks::{Harness, Hook, Lifecycle, LifecycleReply, Origin};
use squeal_keys::files::worktree_id;

fn start(source: &str) -> Hook<Lifecycle> {
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some(source.into()),
            },
        },
    }
}

fn capture(f: &Fixture) -> OpenPrior {
    let key = Key::new(&worktree_id(f.settings.root.to_str().unwrap()), "s", "main").unwrap();
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        OpenPrior::capture(tx, &key, key.resolve(tx)?.as_ref(), Harness::ClaudeCode)
    })
    .unwrap()
}

fn checked(
    f: &Fixture,
    settings: &Settings,
    target: OpenTarget<'_>,
    prior: &OpenPrior,
    source: &str,
) -> Result<LifecycleReply, Refusal> {
    let reply = f.service.lifecycle_with(
        &settings.root,
        Some(settings),
        &start(source),
        Some((target, prior)),
        end(),
    )?;
    Ok(LifecycleReply::decode(&reply).unwrap())
}

#[test]
fn retirement_replacement_and_literal_settings_never_retarget_open() {
    let f = Fixture::new();
    let s = &f.service;
    let settings = &f.settings;
    let inactive = Inactive { history: None };
    let missing = capture(&f);
    let a = f.register();
    let run = |target, settings: &Settings| checked(&f, settings, target, &missing, "startup");
    assert!(matches!(run(inactive, settings), Err(Refusal::Conflict)));
    s.unregister(&settings.root, &a, end()).unwrap();
    assert!(matches!(run(Engine(&a), settings), Err(Refusal::Conflict)));
    let b = f.register();
    assert_ne!(a, b);
    assert!(matches!(run(Engine(&a), settings), Err(Refusal::Conflict)));
    let mut changed = settings.clone();
    changed.home.push(".");
    assert!(matches!(run(Engine(&b), &changed), Err(Refusal::Conflict)));
    let LifecycleReply::Opened(g) = run(Engine(&b), settings).unwrap() else {
        panic!()
    };
    let prior = capture(&f);
    assert!(matches!(
        checked(&f, settings, Engine(&a), &prior, "compact"),
        Err(Refusal::Conflict)
    ));
    assert!(
        checked(&f, settings, Engine(&b), &prior, "compact").unwrap() == LifecycleReply::Kept(g)
    );
}

#[test]
fn peer_epoch_is_required_when_named_even_with_identical_settings() {
    let f = Fixture::new();
    let s = &f.service;
    let settings = &f.settings;
    let missing = capture(&f);
    let bind = || {
        let nonce = hooks::history::mint().unwrap();
        s.registry
            .lock()
            .unwrap()
            .history(
                settings,
                None,
                || hooks::Binding::new(s, settings.clone(), nonce),
                end(),
            )
            .unwrap()
    };
    let first = bind();
    let original = Inactive {
        history: Some(first.epoch()),
    };
    let a = f.register();
    s.unregister(&settings.root, &a, end()).unwrap();
    let run = |settings: &Settings, target| checked(&f, settings, target, &missing, "startup");
    assert!(matches!(run(settings, original), Err(Refusal::Conflict)));
    let next = bind();
    assert!(matches!(run(settings, original), Err(Refusal::Conflict)));
    let target = Inactive {
        history: Some(next.epoch()),
    };
    let mut changed = settings.clone();
    changed.home.push(".");
    assert!(matches!(run(&changed, target), Err(Refusal::Conflict)));
    let LifecycleReply::Opened(g) = run(settings, target).unwrap() else {
        panic!()
    };
    let prior = capture(&f);
    assert!(matches!(
        checked(&f, settings, original, &prior, "resume"),
        Err(Refusal::Conflict)
    ));
    assert!(checked(&f, settings, target, &prior, "reload").unwrap() == LifecycleReply::Kept(g));
}

#[test]
fn offline_open_requires_original_harness_and_explicit_unbound_absence() {
    let f = Fixture::new();
    let missing = capture(&f);
    let run = |target, prior, harness| {
        crate::lifecycle::open_offline_checked(
            &f.service.lifecycle,
            &f._guard,
            &f.settings,
            &Hook {
                harness,
                ..start("startup")
            },
            target,
            prior,
            end(),
        )
    };
    let inactive = Inactive { history: None };
    let claude = Harness::ClaudeCode;
    let epoch = format!("h{}", "a".repeat(32));
    let engine = "b".repeat(32);
    for target in [
        Engine(&engine),
        Inactive {
            history: Some(&epoch),
        },
    ] {
        assert!(matches!(
            run(target, &missing, claude),
            Err(Refusal::Conflict)
        ));
    }
    assert!(matches!(
        run(inactive, &missing, Harness::Codex),
        Err(Refusal::Conflict)
    ));
    let LifecycleReply::Opened(g) = run(inactive, &missing, claude).unwrap() else {
        panic!()
    };
    assert!(matches!(
        run(inactive, &missing, claude),
        Err(Refusal::Conflict)
    ));
    let present = capture(&f);
    assert!(matches!(
        run(inactive, &present, Harness::Codex),
        Err(Refusal::Conflict)
    ));
    assert!(matches!(capture(&f), OpenPrior::Present(p) if p.generation == g));
}

#[test]
fn stale_resume_does_not_revoke_a_linked_receipt_or_sweep_its_consumer() {
    let f = Fixture::new();
    let s = &f.service;
    let mut peer = f.settings.clone();
    repo::git(
        &peer.root,
        &["worktree", "add", "-q", "--detach", "../linked"],
    );
    peer.root = peer.root.parent().unwrap().join("linked");
    let inactive = Inactive { history: None };
    let missing = capture(&f);
    checked(&f, &f.settings, inactive, &missing, "startup").unwrap();
    let stale = capture(&f);
    checked(&f, &f.settings, inactive, &stale, "resume").unwrap();
    let id = s.register(peer.clone(), None, end()).unwrap();
    let engine = s
        .registry
        .lock()
        .unwrap()
        .active(&peer.root, id["registration"].as_str().unwrap(), end())
        .unwrap();
    let child = Hook {
        agent: "child".into(),
        ..start("startup")
    };
    let reply = s.lifecycle(&peer.root, Some(&peer), &child, end()).unwrap();
    let LifecycleReply::Opened(g) = LifecycleReply::decode(&reply).unwrap() else {
        panic!()
    };
    let route = crate::receipts::Route {
        server: s.server.clone(),
        root: peer.root.to_str().unwrap().into(),
        registration: engine.handle.incarnation().into(),
    };
    let receipt = engine
        .book
        .resolve(
            &route,
            &Hook {
                harness: child.harness,
                session: child.session,
                agent: child.agent,
                action: g.clone(),
            },
        )
        .unwrap();
    assert!(matches!(
        checked(&f, &f.settings, inactive, &stale, "resume"),
        Err(Refusal::Conflict)
    ));
    engine.book.quiescent(&receipt).unwrap();
    let key = Key::new(&worktree_id(peer.root.to_str().unwrap()), "s", "child").unwrap();
    writer::snapshot(&s.scratch, StoreKind::Main, |tx| {
        let pin = key.resolve(tx)?.unwrap();
        assert!(pin.generation() == &g);
        assert!(crate::context::owed(tx, &pin)?.is_some());
        Ok(())
    })
    .unwrap();
}
