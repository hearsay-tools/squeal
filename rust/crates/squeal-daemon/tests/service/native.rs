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
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Action::Prepare(Box::new(Prepare {
            generation: Some(generation),
            started_ms: 1,
            process: None,
            command: "sq".into(),
            skill: None,
            event: Event::Start {
                source: Some("resume".into()),
            },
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
    assert!(matches!(
        send(&d, settings(&root), control.clone(), vote.clone()),
        Ok(Reply::Hook {
            reply: HookReply::Verdict { accepted: true, .. },
            ..
        })
    ));
    assert!(send(&d, settings(&root), control, vote).is_err());
    d.shutdown();
}
