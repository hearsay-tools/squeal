use super::*;
use socket::native::{Operation, Prior, Reply, Route};
use squeal_hooks::{Answer, Reply as HookReply};

fn send(d: &Daemon, settings: Settings, op: Operation, hook: Hook) -> Result<Reply, Refusal> {
    let value = call(
        d,
        Request::Native {
            settings,
            op: op.clone(),
            hook: hook.clone(),
        },
    )?;
    Reply::decode(&op, &hook, &value)
}

fn paired(generation: Generation) -> Hook {
    event(
        "main",
        Some(generation),
        Event::Start {
            source: Some("resume".into()),
        },
    )
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn event(agent: &str, generation: Option<Generation>, event: Event) -> Hook {
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: agent.into(),
        action: Action::Prepare(Box::new(Prepare {
            generation,
            started_ms: now(),
            process: None,
            command: "sq".into(),
            skill: None,
            event,
        })),
    }
}

#[test]
fn paired_history_requires_the_original_epoch_for_a_vote() {
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let g = open(&d, &root, start("main", "resume"));
    let op = Operation::Admit {
        engine: None,
        prior: Prior::Paired,
    };
    let Reply::Hook {
        route: Route::History(epoch),
        reply:
            HookReply::Answer {
                generation: Some(actual),
                report: Some(report),
                answer: Answer::Context(_),
            },
    } = send(&d, settings(&root), op, paired(g.clone())).unwrap()
    else {
        panic!("expected held registration")
    };
    assert!(g == actual);
    let vote = Hook {
        action: Action::Verdict {
            report,
            accepted: true,
        },
        ..paired(g)
    };
    assert!(
        send(
            &d,
            settings(&root),
            Operation::Control {
                epoch: format!("h{}", "0".repeat(32))
            },
            vote.clone()
        )
        .is_err()
    );
    let control = Operation::Control { epoch };
    assert_eq!(
        send(&d, changed(&root), control.clone(), vote.clone()).err(),
        Some(Refusal::Conflict)
    );
    assert!(owed(&d));
    assert!(matches!(
        send(&d, settings(&root), control.clone(), vote.clone()),
        Ok(Reply::Hook {
            reply: HookReply::Verdict { accepted: true, .. },
            ..
        })
    ));
    assert!(!owed(&d));
    assert!(send(&d, settings(&root), control, vote).is_err());
    d.shutdown();
}

fn changed(root: &Path) -> Settings {
    let mut s = settings(root);
    s.home = "/tmp/.".into();
    s
}

fn owed(d: &Daemon) -> bool {
    writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
        let c = key(&d.root, "main").resolve(tx)?.unwrap();
        Ok(context::owed(tx, &c)?.is_some())
    })
    .unwrap()
}

#[test]
fn engine_arrival_retires_the_offer_and_never_redirects_admit_or_vote() {
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let g = open(&d, &root, start("main", "resume"));
    let admit = |s, engine, generation| {
        send(
            &d,
            s,
            Operation::Admit {
                engine,
                prior: Prior::Paired,
            },
            paired(generation),
        )
    };
    let bogus = Some("0".repeat(32));
    assert_eq!(
        admit(settings(&root), bogus.clone(), g.clone()).err(),
        Some(Refusal::NotRegistered)
    );
    let Reply::Hook {
        route: Route::History(epoch),
        reply: HookReply::Answer {
            report: Some(report),
            ..
        },
    } = admit(settings(&root), None, g.clone()).unwrap()
    else {
        panic!("expected offer")
    };
    let id = register(&d, &root);
    let vote = Hook {
        action: Action::Verdict {
            report,
            accepted: true,
        },
        ..paired(g.clone())
    };
    assert_eq!(
        send(&d, settings(&root), Operation::Control { epoch }, vote).err(),
        Some(Refusal::Conflict)
    );
    for (s, target) in [
        (settings(&root), None),
        (settings(&root), bogus),
        (changed(&root), Some(id.clone())),
    ] {
        assert_eq!(admit(s, target, g.clone()).err(), Some(Refusal::Conflict));
    }
    assert!(owed(&d));
    let next = open(&d, &root, start("main", "resume"));
    assert_eq!(
        admit(settings(&root), Some(id.clone()), g).err(),
        Some(Refusal::Conflict)
    );
    let Reply::Hook {
        route: Route::Engine(actual),
        reply:
            HookReply::Answer {
                report: Some(report),
                generation: Some(generation),
                ..
            },
    } = admit(settings(&root), Some(id.clone()), next.clone()).unwrap()
    else {
        panic!("expected live offer")
    };
    assert_eq!(actual, id);
    assert!(generation == next);
    let vote = Hook {
        action: Action::Verdict {
            report,
            accepted: false,
        },
        ..paired(next)
    };
    call(
        &d,
        Request::Hook {
            root,
            registration: id,
            hook: vote,
        },
    )
    .unwrap();
    assert!(owed(&d));
    d.shutdown();
}

#[test]
fn missing_noninteractive_prompt_is_silent_on_history_and_engine_only_while_absent() {
    use squeal_daemon::consumers::preflight;
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let prompt = |engine, prior| {
        send(
            &d,
            settings(&root),
            Operation::Admit { engine, prior },
            event("main", None, Event::Prompt { interactive: false }),
        )
    };
    assert!(matches!(
        prompt(None, Prior::Missing),
        Ok(Reply::Hook {
            route: Route::History(_),
            reply: HookReply::Answer {
                generation: None,
                answer: Answer::Silent,
                report: None
            },
        })
    ));
    assert!(lookup(&d, &root, "main").is_none());
    let id = Some(register(&d, &root));
    assert!(matches!(
        prompt(id.clone(), Prior::Missing),
        Ok(Reply::Hook {
            reply: HookReply::Answer {
                generation: None,
                answer: Answer::Silent,
                report: None
            },
            ..
        })
    ));
    open(&d, &root, start("main", "resume"));
    let c = lookup(&d, &root, "main").unwrap();
    let mut stamp = writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
        preflight(tx, c.key(), Some(&c), Harness::ClaudeCode)
    })
    .unwrap()
    .unwrap();
    stamp.turn += 1;
    assert_eq!(
        prompt(id.clone(), Prior::Missing).err(),
        Some(Refusal::Conflict)
    );
    assert_eq!(
        prompt(id, Prior::Expected(stamp)).err(),
        Some(Refusal::Conflict)
    );
    assert!(lookup(&d, &root, "main").unwrap() == c);
    assert!(owed(&d));
    d.shutdown();
}

#[path = "native_stamps.rs"]
mod stamps;

#[path = "native_dispatch.rs"]
mod dispatch;

#[path = "native_pair.rs"]
mod pair;

#[path = "native_hosts.rs"]
mod native_hosts;
