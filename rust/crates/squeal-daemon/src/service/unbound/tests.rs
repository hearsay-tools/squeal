use super::*;
use squeal_hooks::{Event, Harness, Prepare};
use std::{sync::Barrier, thread};

fn settings() -> Settings {
    Settings {
        root: "/root".into(),
        home: "/home".into(),
        git: "/git".into(),
        node: "/node".into(),
        bundle: "/bundle".into(),
        env: Default::default(),
    }
}

fn prepare() -> Hook {
    Hook {
        harness: Harness::ClaudeCode,
        session: "session".into(),
        agent: "main".into(),
        action: Action::Prepare(Box::new(Prepare {
            generation: None,
            started_ms: 1,
            process: None,
            command: "squeal".into(),
            skill: None,
            event: Event::StopSlow { guarded: false },
        })),
    }
}

fn control(action: Action) -> Hook {
    Hook {
        action,
        ..prepare()
    }
}

fn expiry() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

#[test]
fn cancel_during_projection_wins_once_before_binding() {
    let table = Table::default();
    let id = table
        .reserve(&settings(), &prepare(), expiry())
        .unwrap()
        .park(ProgressFixture)
        .unwrap();
    let poll = control(Action::Poll(id.clone()));
    let cancel = control(Action::Cancel(id));
    let barrier = Barrier::new(2);
    thread::scope(|s| {
        s.spawn(|| {
            let (mut checkout, _) = table.poll(&settings(), &poll).unwrap();
            barrier.wait();
            barrier.wait();
            assert!(matches!(checkout.win(), Err(Refusal::Conflict)));
        });
        barrier.wait();
        assert!(matches!(
            table.poll(&settings(), &poll),
            Err(Refusal::Conflict)
        ));
        table.cancel(&settings(), &cancel).unwrap();
        assert_eq!(table.cancel(&settings(), &cancel), Err(Refusal::Conflict));
        barrier.wait();
    });
}

struct ProgressFixture;
impl Progress for ProgressFixture {
    fn retained(&self) -> Result<Retained<'_>> {
        Ok(Retained {
            slow: None,
            other_bytes: 0,
        })
    }
}

#[test]
fn rotation_keeps_the_original_and_spend_precedes_live_binding() {
    let table = Table::default();
    let end = expiry();
    let first = table
        .reserve(&settings(), &prepare(), end)
        .unwrap()
        .park(ProgressFixture)
        .unwrap();
    let old = control(Action::Poll(first.clone()));
    let (checkout, progress) = table.poll(&settings(), &old).unwrap();
    let second = checkout.park(progress).unwrap();
    assert!(first != second);
    assert!(table.poll(&settings(), &old).is_err());
    assert_eq!(
        table.cancel(&settings(), &control(Action::Cancel(first))),
        Err(Refusal::Conflict)
    );
    let poll = control(Action::Poll(second.clone()));
    let (checkout, _) = table.poll(&settings(), &poll).unwrap();
    assert!(checkout.original() == &prepare());
    assert_eq!(checkout.expiry(), end);
    checkout.spend().unwrap();
    // A lost terminal reply cannot lead to another admission.
    assert!(table.poll(&settings(), &poll).is_err());
    assert_eq!(
        table.cancel(&settings(), &control(Action::Cancel(second))),
        Err(Refusal::Conflict)
    );
}

#[test]
fn only_the_issuing_service_and_literal_settings_and_identity_can_control() {
    let table = Table::default();
    let id = table
        .reserve(&settings(), &prepare(), expiry())
        .unwrap()
        .park(ProgressFixture)
        .unwrap();
    let poll = control(Action::Poll(id.clone()));
    let cancel = control(Action::Cancel(id));
    let replacement = Table::<ProgressFixture>::default();
    assert!(replacement.poll(&settings(), &poll).is_err());
    assert!(replacement.cancel(&settings(), &cancel).is_err());
    let mut env = settings();
    env.env.insert("X".into(), "Y".into());
    for wrong in [
        Settings {
            root: "/root/.".into(),
            ..settings()
        },
        env,
    ] {
        assert!(table.poll(&wrong, &poll).is_err());
        assert!(table.cancel(&wrong, &cancel).is_err());
    }
    for wrong in [
        Hook {
            harness: Harness::Codex,
            ..poll.clone()
        },
        Hook {
            session: "other".into(),
            ..poll.clone()
        },
        Hook {
            agent: "child".into(),
            ..poll.clone()
        },
    ] {
        assert!(table.poll(&settings(), &wrong).is_err());
        assert!(
            table
                .cancel(
                    &settings(),
                    &Hook {
                        action: cancel.action.clone(),
                        ..wrong
                    }
                )
                .is_err()
        );
    }
    assert!(table.cancel(&settings(), &poll).is_err());
    assert!(table.poll(&settings(), &cancel).is_err());
    table.cancel(&settings(), &cancel).unwrap();
    assert!(table.poll(&settings(), &poll).is_err());
}
