//! Live boundary driver tests. Exercise dispatch and both halves of a host vote.
use super::*;
use crate::consumers::{Key, Slot};
use squeal_hooks::{Answer, Reply, ReportId, header};

fn event(harness: Harness, agent: &str, g: Option<Generation>, event: Event) -> Hook {
    let mut hook = prepare(agent, g);
    hook.harness = harness;
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    p.event = event;
    hook
}

fn call(f: &Fixture, id: &str, hook: Hook) -> Result<Reply, Refusal> {
    let v = f.service.dispatch(
        Request::Hook {
            registration: id.into(),
            root: f.settings.root.clone(),
            hook: Hook::decode(&hook.encode().unwrap()).unwrap(),
        },
        end(),
    )?;
    Ok(Reply::decode(&v).unwrap())
}

/// `late::beside_edit` for the service: only "busy, ask again" is no answer.
fn beside_edit<T>(mut ask: impl FnMut() -> Result<T, Refusal>) -> T {
    crate::late::beside_edit(|| {
        ask().map_err(|e| match e {
            Refusal::Busy => std::io::ErrorKind::WouldBlock.into(),
            e => std::io::Error::other(format!("{e:?}")),
        })
    })
}

/// The hook before an edit, with nothing to tell.
fn begins_an_edit(f: &Fixture, id: &str, session: Option<&str>) {
    let tool = Event::Before {
        tool: "Edit".into(),
        command: None,
        cwd: "/".into(),
        stays: false,
    };
    let mut hook = event(Harness::ClaudeCode, "main", None, tool);
    if let Some(session) = session {
        hook.session = session.into();
    }
    let reply = call(f, id, hook).unwrap();
    assert!(matches!(reply, Reply::Answer { report: None, .. }));
}

fn vote(f: &Fixture, id: &str, hook: &Hook, report: ReportId, accepted: bool) {
    let action = Action::Verdict { report, accepted };
    assert!(
        call(
            f,
            id,
            Hook {
                action: action.clone(),
                ..hook.clone()
            }
        )
        .unwrap()
        .matches_control(&action)
    );
}

fn disposition(
    f: &Fixture,
    harness: Harness,
    agent: &str,
    origin: Origin,
) -> Result<LifecycleReply, Refusal> {
    disposition_in(f, harness, ("s", agent), origin)
}

fn disposition_in(
    f: &Fixture,
    harness: Harness,
    (session, agent): (&str, &str),
    origin: Origin,
) -> Result<LifecycleReply, Refusal> {
    let hook = Hook {
        harness,
        session: session.into(),
        agent: agent.into(),
        action: Lifecycle::Open {
            origin,
            process: None,
        },
    };
    let v = f.service.dispatch(
        Request::HookLifecycle {
            root: f.settings.root.clone(),
            hook,
        },
        end(),
    )?;
    Ok(LifecycleReply::decode(&v).unwrap())
}

fn lifecycle(f: &Fixture, harness: Harness, agent: &str, origin: Origin) -> Generation {
    let LifecycleReply::Opened(g) = disposition(f, harness, agent, origin).unwrap() else {
        panic!("expected open")
    };
    g
}

fn owed(f: &Fixture, agent: &str) -> Option<bool> {
    let root = f.settings.root.to_str().unwrap();
    let key = Key::new(
        &squeal_store::layout::worktree_id_of_real_path(root),
        "s",
        agent,
    )
    .unwrap();
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        key.resolve(tx)?
            .unwrap()
            .read(tx, Slot::RegistrationOwed)
            .map(|p| p.primer())
    })
    .unwrap()
}

fn kept(hook: &Hook) -> Hook {
    let Action::Prepare(p) = &hook.action else {
        unreachable!()
    };
    Hook {
        action: Action::PrepareKept(p.clone()),
        ..hook.clone()
    }
}

#[test]
fn paired_start_reoffers_exact_generation_after_loss() {
    let f = Fixture::new();
    let g = open(&f.service, &f.settings);
    let id = f.register();
    let hook = event(
        Harness::ClaudeCode,
        "main",
        Some(g.clone()),
        Event::Start {
            source: Some("resume".into()),
        },
    );
    let mut previous = None;
    for accepted in [false, true] {
        let Reply::Answer {
            generation: Some(got),
            report: Some(report),
            answer: Answer::Context(text),
        } = call(&f, &id, hook.clone()).unwrap()
        else {
            panic!("expected registration")
        };
        assert!(got == g);
        assert!(!text.as_str().unwrap().contains(header::OPENING));
        if let Some(old) = previous.replace(text.clone()) {
            assert!(old == text);
        }
        assert_eq!(owed(&f, "main"), Some(false));
        vote(&f, &id, &hook, report, accepted);
    }
    assert_eq!(owed(&f, "main"), None);
    assert!(call(&f, &id, hook).is_err()); // no debt is not a second start
}

#[test]
fn compact_disposition_not_the_owed_bit_decides_whether_to_collect() {
    let f = Fixture::new();
    let id = f.register();
    let source = Some(squeal_json::JsString::from("compact"));
    let open = || {
        disposition(
            &f,
            Harness::ClaudeCode,
            "main",
            Origin::Start {
                source: source.clone(),
            },
        )
    };
    let LifecycleReply::Opened(g) = open().unwrap() else {
        panic!("expected fresh open")
    };
    let hook = event(
        Harness::ClaudeCode,
        "main",
        Some(g.clone()),
        Event::Start {
            source: source.clone(),
        },
    );
    let Reply::Answer {
        report: Some(r),
        answer: Answer::Context(text),
        ..
    } = call(&f, &id, hook.clone()).unwrap()
    else {
        panic!("new compact")
    };
    assert!(text.as_str().unwrap().contains(header::OPENING));
    vote(&f, &id, &hook, r, false);
    assert!(matches!(open(), Ok(LifecycleReply::Kept(same)) if same == g));
    let Reply::Answer {
        report: None,
        answer: Answer::Context(text),
        ..
    } = call(&f, &id, kept(&hook)).unwrap()
    else {
        panic!("kept compact")
    };
    assert!(text == header::primer(Harness::ClaudeCode, &"sq".into()));
    assert_eq!(owed(&f, "main"), Some(true));
}

#[path = "boundary/live.rs"]
mod live;
#[path = "boundary/registration.rs"]
mod registration;

#[test]
fn raced_in_turn_keep_cannot_collect_another_open() {
    let f = Fixture::new();
    let id = f.register();
    let g = lifecycle(
        &f,
        Harness::Codex,
        "child",
        Origin::InTurn { primed: false },
    );
    let hook = event(
        Harness::Codex,
        "child",
        Some(g),
        Event::Prompt { interactive: true },
    );
    assert!(matches!(
        disposition(
            &f,
            Harness::Codex,
            "child",
            Origin::InTurn { primed: false }
        ),
        Err(Refusal::Conflict)
    ));
    assert_eq!(owed(&f, "child"), Some(true));
    let Reply::Answer {
        report: Some(r),
        answer: Answer::Context(_),
        ..
    } = call(&f, &id, hook.clone()).unwrap()
    else {
        panic!("original open")
    };
    vote(&f, &id, &hook, r, true);
    assert_eq!(owed(&f, "child"), None);
}

#[test]
fn pi_reload_keeps_a_lost_registration_for_the_next_run() {
    let f = Fixture::new();
    let id = f.register();
    let h = Harness::Pi;
    let source = Some(squeal_json::JsString::from("reload"));
    let open = || {
        disposition(
            &f,
            h,
            "main",
            Origin::Start {
                source: source.clone(),
            },
        )
    };
    let LifecycleReply::Opened(g) = open().unwrap() else {
        panic!("expected fresh open")
    };
    let hook = event(
        h,
        "main",
        Some(g.clone()),
        Event::Start {
            source: source.clone(),
        },
    );
    let Reply::PiAnswer {
        generation,
        report: Some(r),
        answer: Answer::Text(Some(_)),
        registration: squeal_hooks::PiRegistration::Included,
    } = call(&f, &id, hook.clone()).unwrap()
    else {
        panic!("new reload")
    };
    assert!(generation == g);
    vote(&f, &id, &hook, r, false);
    assert!(matches!(open(), Ok(LifecycleReply::Kept(same)) if same == g));
    let Reply::Answer {
        generation: Some(kept),
        report: None,
        answer: Answer::Text(None),
    } = call(&f, &id, kept(&hook)).unwrap()
    else {
        panic!("kept reload")
    };
    assert!(kept == g);
    assert_eq!(owed(&f, "main"), Some(false));
    let run = event(h, "main", Some(g.clone()), Event::Run);
    let Reply::Renewed {
        prior,
        generation,
        report,
        answer: Answer::Run {
            primer: Some(_),
            news: Some(_),
        },
    } = call(&f, &id, run.clone()).unwrap()
    else {
        panic!("expected renewal")
    };
    assert!(prior == g && generation != g);
    vote(&f, &id, &run, report, true);
    assert_eq!(owed(&f, "main"), None);
}

#[path = "boundary/beside.rs"]
mod beside;
#[path = "boundary/drained.rs"]
mod drained;
#[path = "boundary/held.rs"]
mod held;
#[path = "boundary/history.rs"]
mod history;
