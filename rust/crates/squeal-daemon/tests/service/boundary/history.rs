use super::*;
use crate::service::{HistoryAccess, HistoryRequest};

fn peer(f: &Fixture, hook: &Hook, accepted: bool) -> Result<Reply, Refusal> {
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

fn main(f: &Fixture) -> Key {
    Key::new(
        &squeal_keys::files::worktree_id(f.settings.root.to_str().unwrap()),
        "s",
        "main",
    )
    .unwrap()
}

fn stop(f: &Fixture) {
    let id = main(f).identity().worktree_id.clone();
    let mut ticket = f.service.writers[0]
        .submit(Job::new(id.clone(), Priority::Edit, move |tx| {
            tx.execute(
                "INSERT INTO meta VALUES('daemon-stopped:'||?,?)",
                [&id, r#"{"at":5,"tree":null,"untilStart":true}"#],
            )
        }))
        .unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(writer::Completion::Committed(1)) => true,
        _ => panic!("expected one stop"),
    });
}

fn tool() -> Hook {
    event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::PostToolBatch { edited: true },
    )
}

fn quiet(reply: Reply) {
    assert!(matches!(
        reply,
        Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        }
    ));
}

fn context(reply: Reply) -> (Generation, String) {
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
    quiet(
        peer(
            &f,
            &event(
                Harness::ClaudeCode,
                "main",
                None,
                Event::Prompt { interactive: false },
            ),
            true,
        )
        .unwrap(),
    );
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
    let (renewed, text) = context(peer(&f, &prompt, true).unwrap());
    assert!(renewed != original && !text.contains(header::OPENING));
    assert_eq!(owed(&f, "main"), None);
    quiet(peer(&f, &prompt, true).unwrap());
}

#[test]
fn stopped_prompt_and_tool_reoffer_original_primer_then_stay_quiet() {
    let f = Fixture::new();
    stop(&f);
    let prompt = prepare("main", None);
    let (first, text) = context(peer(&f, &prompt, false).unwrap());
    assert!(
        text.contains(header::OPENING) && text.contains("sq start"),
        "{text}"
    );
    assert_eq!(owed(&f, "main"), Some(true));
    let (second, text) = context(peer(&f, &tool(), true).unwrap());
    assert!(second != first && text.contains(header::OPENING));
    assert_eq!(owed(&f, "main"), None);
    for hook in [&tool(), &prompt] {
        quiet(peer(&f, hook, true).unwrap());
    }
}
