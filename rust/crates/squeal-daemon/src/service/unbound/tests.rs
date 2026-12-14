mod limits;
use super::*;
use squeal_hooks::{Event, Harness, Prepare};
use std::{sync::mpsc, thread};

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
    let (mut checkout, _) = table.poll(&settings(), &poll).unwrap();
    thread::scope(|s| {
        s.spawn(|| {
            assert!(matches!(
                table.poll(&settings(), &poll),
                Err(Refusal::Conflict)
            ));
            table.cancel(&settings(), &cancel).unwrap();
            assert_eq!(table.cancel(&settings(), &cancel), Err(Refusal::Conflict));
        });
    });
    assert_eq!(checkout.win(), Err(Refusal::Conflict));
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

#[test]
fn winning_trim_before_cancel_keeps_capacity_and_rotates_only_after_commit() {
    struct Idle {
        trimmed: bool,
    }
    impl Progress for Idle {
        fn retained(&self) -> Result<Retained<'_>> {
            ProgressFixture.retained()
        }
    }
    let mut wait = prepare();
    let Action::Prepare(p) = &mut wait.action else {
        unreachable!()
    };
    p.event = Event::Wait { timeout_ms: 60_000 };
    let table = Table::default();
    let end = expiry();
    let id = table
        .reserve(&settings(), &wait, end)
        .unwrap()
        .park(Idle { trimmed: false })
        .unwrap();
    let old = control(Action::Poll(id.clone()));
    let cancel = control(Action::Cancel(id));
    let (mut slot, mut idle) = table.poll(&settings(), &old).unwrap();
    slot.win().unwrap();
    assert_eq!(table.cancel(&settings(), &cancel), Err(Refusal::Conflict));
    assert!(table.poll(&settings(), &old).is_err());
    assert_eq!(slot.win(), Err(Refusal::Conflict));
    assert!(!idle.trimmed);
    idle.trimmed = true; // Confirmed intermediate effect.
    let next = slot.park(idle).unwrap();
    assert!(table.poll(&settings(), &old).is_err());
    let new = control(Action::Poll(next));
    let (mut slot, idle) = table.poll(&settings(), &new).unwrap();
    assert!(idle.trimmed && slot.original() == &wait);
    assert_eq!(slot.expiry(), end);
    slot.win().unwrap();
    drop(slot); // Lost writer result. Do not retry or park.
    assert!(table.poll(&settings(), &new).is_err());
}

#[test]
fn cancellation_can_win_inside_progress_validation() {
    struct Gate(Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>);
    impl Progress for Gate {
        fn retained(&self) -> Result<Retained<'_>> {
            if let Some((entered, release)) = &self.0 {
                entered.send(()).unwrap();
                // A regression holding the table lock here must fail, not hang.
                release.recv_timeout(Duration::from_secs(5)).unwrap();
            }
            ProgressFixture.retained()
        }
    }
    let (entered, at_gate) = mpsc::channel();
    let (release, proceed) = mpsc::channel();
    let table = Table::default();
    let id = table
        .reserve(&settings(), &prepare(), expiry())
        .unwrap()
        .park(Gate(None))
        .unwrap();
    let (slot, _) = table
        .poll(&settings(), &control(Action::Poll(id.clone())))
        .unwrap();
    thread::scope(|s| {
        let pending = s.spawn(move || slot.park(Gate(Some((entered, proceed)))));
        at_gate.recv_timeout(Duration::from_secs(5)).unwrap();
        table
            .cancel(&settings(), &control(Action::Cancel(id)))
            .unwrap();
        release.send(()).unwrap();
        assert!(matches!(pending.join().unwrap(), Err(Refusal::Conflict)));
    });
    assert!(table.slots.lock().unwrap().is_empty());
}

#[test]
fn first_stop_checkout_cannot_repark_over_cancel_or_a_new_epoch() {
    let table = Table::default();
    let first = |epoch| First {
        key: crate::consumers::Key::new("root", "session", "main").unwrap(),
        harness: Harness::ClaudeCode,
        epoch,
    };
    let park = |epoch| {
        let slot = table.reserve_first(first(epoch), expiry()).unwrap();
        let id = slot.next_id().unwrap();
        slot.publish_first(id.clone(), ()).unwrap();
        id
    };
    let id = park(1);
    let (old, ()) = table.poll_first(&first(1), &id).unwrap();
    table.cancel_first(&first(1), &id).unwrap();
    let next = park(1);
    let token = old.next_id().unwrap();
    assert_eq!(old.publish_first(token, ()), Err(Refusal::Conflict));
    let (old, ()) = table.poll_first(&first(1), &next).unwrap();
    let final_id = park(2);
    assert_eq!(old.spend(), Err(Refusal::Conflict));
    table.cancel_first(&first(2), &final_id).unwrap();
}
