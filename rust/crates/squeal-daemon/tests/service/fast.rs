//! Live fast driver tests.
use super::*;
use squeal_hooks::{Answer, Reply};

fn call(f: &Fixture, id: &str, hook: Hook) -> Result<Reply, Refusal> {
    let value = f.service.dispatch(
        Request::Hook {
            registration: id.into(),
            root: f.settings.root.clone(),
            hook,
        },
        end(),
    )?;
    Ok(Reply::decode(&value).unwrap())
}

fn stop(agent: &str, event: Event) -> Hook {
    let mut hook = prepare(agent, None);
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    p.event = event;
    hook
}

#[test]
fn unregistered_quiet_stop_does_not_open_a_consumer() {
    let f = Fixture::new();
    let id = f.register();
    let mut hook = stop(
        "main",
        Event::Stop {
            active: true,
            guarded: false,
        },
    );
    hook.harness = Harness::Codex;
    assert!(matches!(
        call(&f, &id, hook),
        Ok(Reply::Answer {
            generation: None,
            report: None,
            answer: Answer::Silent
        })
    ));
}

#[path = "fast/live.rs"]
mod live;

#[path = "fast/history.rs"]
mod history;
