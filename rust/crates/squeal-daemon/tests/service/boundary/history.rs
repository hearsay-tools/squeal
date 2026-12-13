use super::*;
use crate::service::{HistoryAccess, HistoryRequest};

pub(super) fn peer(f: &Fixture, hook: &Hook, accepted: bool) -> Result<Reply, Refusal> {
    let mut epoch = String::new();
    let history = HistoryAccess(&f.service);
    let value = history.admit(
        &f.settings,
        hook,
        HistoryRequest::Prepare(None),
        end(),
        |h| {
            epoch = h.epoch().to_owned();
            Ok(hooks::drive(h.call()?, hook)?.encode()?)
        },
    )?;
    let answer = Reply::decode(&value).unwrap();
    if let Reply::Answer {
        report: Some(report),
        ..
    } = &answer
    {
        let vote = Hook {
            action: Action::Verdict {
                report: report.clone(),
                accepted,
            },
            ..hook.clone()
        };
        history.admit(
            &f.settings,
            &vote,
            HistoryRequest::Bound(&epoch),
            end(),
            |h| {
                let reply = hooks::drive(h.call()?, &vote)?;
                assert!(reply.matches_control(&vote.action));
                Ok(reply.encode()?)
            },
        )?;
    }
    Ok(answer)
}

pub(super) fn main(f: &Fixture) -> Key {
    Key::new(
        &squeal_keys::files::worktree_id(f.settings.root.to_str().unwrap()),
        "s",
        "main",
    )
    .unwrap()
}

pub(super) fn stop(f: &Fixture) {
    let id = main(f).identity().worktree_id.clone();
    change(
        f,
        Job::new(id.clone(), Priority::Edit, move |tx| {
            tx.execute(
                "INSERT INTO meta VALUES('daemon-stopped:'||?,?)",
                [&id, r#"{"at":5,"tree":null,"untilStart":true}"#],
            )
        }),
    );
}

fn change(f: &Fixture, job: Job<usize>) {
    let mut ticket = f.service.writers[0].submit(job).unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(writer::Completion::Committed(1)) => true,
        _ => panic!("expected one change"),
    });
}

pub(super) fn tool() -> Hook {
    event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::PostToolBatch { edited: true },
    )
}

pub(super) fn quiet(reply: Reply) {
    assert!(matches!(
        reply,
        Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        }
    ));
}

pub(super) fn context(reply: Reply) -> (Generation, String) {
    let Reply::Answer {
        generation: Some(g),
        report: Some(_),
        answer: Answer::Context(text),
    } = reply
    else {
        panic!("expected held context")
    };
    (g, text.as_str().unwrap().into())
}

#[test]
fn launch_eligibility_cannot_be_used_as_a_skipped_ensure() {
    let f = Fixture::new();
    let prompt = prepare("main", None);
    let unattended = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::Prompt { interactive: false },
    );
    quiet(peer(&f, &unattended, true).unwrap());
    for hook in [&tool(), &prompt] {
        assert!(matches!(peer(&f, hook, false), Err(Refusal::Unavailable)));
    }
    assert!(
        writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| main(&f)
            .resolve(tx))
        .unwrap()
        .is_none()
    );
    let original = open(&f.service, &f.settings);
    assert!(matches!(
        peer(&f, &tool(), false),
        Err(Refusal::Unavailable)
    ));
    let (renewed, text) = context(peer(&f, &unattended, true).unwrap());
    assert!(renewed != original && !text.contains(header::OPENING));
    assert_eq!(owed(&f, "main"), None);
    quiet(peer(&f, &prompt, true).unwrap());
}

#[test]
fn stopped_prompt_and_tool_reoffer_original_primer_then_stay_quiet() {
    for (harness, prompt, tool) in [
        (
            Harness::ClaudeCode,
            Event::Prompt { interactive: true },
            Event::PostToolBatch { edited: true },
        ),
        (
            Harness::Codex,
            Event::Prompt { interactive: true },
            Event::PostToolUse,
        ),
        (
            Harness::Antigravity,
            Event::PreInvocation { first: true },
            Event::PreInvocation { first: false },
        ),
    ] {
        let f = Fixture::new();
        stop(&f);
        let prompt = event(harness, "main", None, prompt);
        let tool = event(harness, "main", None, tool);
        let (first, text) = context(peer(&f, &prompt, false).unwrap());
        assert!(
            text.contains(header::OPENING) && text.contains("sq start"),
            "{text}"
        );
        assert_eq!(owed(&f, "main"), Some(true));
        let (second, text) = context(peer(&f, &tool, true).unwrap());
        assert!(second != first && text.contains(header::OPENING));
        assert_eq!(owed(&f, "main"), None);
        for hook in [&tool, &prompt] {
            quiet(peer(&f, hook, true).unwrap());
        }
    }
}

#[test]
fn a_fresh_stored_beat_without_an_engine_cannot_reset_the_paid_turn() {
    let f = Fixture::new();
    stop(&f);
    let prompt = prepare("main", None);
    context(peer(&f, &tool(), true).unwrap());
    let stamp = || {
        writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
            main(&f).resolve(tx)?.unwrap().turn_stamp(tx)
        })
        .unwrap()
    };
    let before = stamp();
    let root = f.settings.root.to_str().unwrap().to_owned();
    let socket = f
        .service
        .scratch
        .socket()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let at = hooks::now().unwrap();
    change(
        &f,
        Job::new(
            main(&f).identity().worktree_id.clone(),
            Priority::Edit,
            move |tx| {
                let id = crate::ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
                tx.execute(
                    "UPDATE worktrees SET daemon_socket=?, daemon_version='v', daemon_started_at=1,
            daemon_heartbeat_at=?, daemon_heartbeat_interval_ms=30000 WHERE id=?",
                    (&socket, at, id),
                )
            },
        ),
    );
    for hook in [prompt, tool()] {
        assert!(matches!(peer(&f, &hook, true), Err(Refusal::Unavailable)));
        assert!(stamp() == before);
    }
}

#[test]
fn unreadable_policy_refuses_renewal_without_discarding_the_saved_debt() {
    let f = Fixture::new();
    stop(&f);
    let g = open(&f.service, &f.settings);
    fs::create_dir(f.settings.root.join("squeal.config.json")).unwrap();
    assert_eq!(peer(&f, &tool(), false).err(), Some(Refusal::Failed));
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        let c = main(&f).resolve(tx)?.unwrap();
        assert!(c.generation() == &g);
        assert!(!crate::context::owed(tx, &c)?.unwrap().primer);
        Ok(())
    })
    .unwrap();
}

#[path = "history_races.rs"]
mod races;
