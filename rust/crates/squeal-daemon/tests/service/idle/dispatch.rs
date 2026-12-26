use super::*;
use crate::socket::native::{Operation, Prior};

fn admit(s: &Session<'_>) -> WaitId {
    let stamp = s.read(|tx, c| Ok(c.turn_stamp(tx)?.stamp(None)));
    let op = Operation::Admit {
        engine: None,
        prior: Prior::Expected(stamp),
    };
    let (route, reply) = native_hook(s.f, &s.hook(s.wait()), op).unwrap();
    assert!(route == Route::Unbound);
    pending(reply)
}

#[test]
fn wait_rotates_then_wakes_only_a_current_vote_pays() {
    for stale in [false, true] {
        let f = Fixture::new();
        let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
        let first = admit(&s);
        let poll = s.hook(Action::Poll(first.clone()));
        let (route, reply) = native_hook(&f, &poll, Operation::Observe).unwrap();
        assert!(route == Route::Unbound);
        let id = pending(reply);
        assert!(id != first);
        sql(&f, RED);
        let (
            Route::History(epoch),
            Reply::Answer {
                report: Some(report),
                answer: Answer::Wake(_),
                ..
            },
        ) = native_hook(&f, &s.hook(Action::Poll(id)), Operation::Observe).unwrap()
        else {
            panic!("expected historical wake")
        };
        assert!(s.idle().is_some());
        if stale {
            f.register();
        }
        let vote = s.hook(Action::Verdict {
            report,
            accepted: true,
        });
        let result = native_hook(&f, &vote, Operation::Control { epoch });
        if stale {
            assert!(result.is_err());
        } else {
            assert!(result.unwrap().1.matches_control(&vote.action));
        }
        assert_eq!(s.idle().is_some(), stale);
    }
}

#[test]
fn wait_binds_even_when_the_first_engine_reply_is_pending() {
    let f = Fixture::new();
    let mut s = seed(&f, Harness::ClaudeCode, None);
    let id = admit(&s);
    s.registration = f.register();
    let (route, reply) =
        native_hook(&f, &s.hook(Action::Poll(id.clone())), Operation::Observe).unwrap();
    assert!(route == Route::Engine(s.registration.clone()));
    let next = pending(reply);
    for token in [id, next.clone()] {
        assert_eq!(
            native_hook(&f, &s.hook(Action::Cancel(token)), Operation::Observe).err(),
            Some(Refusal::Conflict)
        );
    }
    assert!(s.call(Action::Cancel(next.clone())).unwrap() == Reply::Cancelled(next));
}

/// 032-986: the History and then the engine come from another terminal than the
/// wait. Its token stays with its own settings, whatever the root holds then.
#[test]
fn a_wait_of_another_terminal_follows_the_history_and_then_the_engine() {
    let f = Fixture::new();
    f.service.root_preflight(&f.settings, end()).unwrap();
    let mut s = seed(&f, Harness::ClaudeCode, None);
    let (own, send) = (elsewhere(&f), |action, op| {
        native_from(&f, &elsewhere(&f), &s.hook(action), op)
    });
    let op = Operation::Admit {
        engine: None,
        prior: Prior::Expected(s.read(|tx, c| Ok(c.turn_stamp(tx)?.stamp(None)))),
    };
    let first = pending(send(s.wait(), op).unwrap().1);
    let (route, reply) = send(Action::Poll(first), Operation::Observe).unwrap();
    assert!(route == Route::Unbound);
    let next = Action::Poll(pending(reply));
    let mut matters = own.clone();
    matters.env.insert("CI".into(), "true".into());
    for not_its_own in [&f.settings, &matters] {
        let refused = native_from(&f, not_its_own, &s.hook(next.clone()), Operation::Observe);
        assert_eq!(refused.err(), Some(Refusal::Conflict));
    }
    let id = f.register();
    let (route, reply) = send(next, Operation::Observe).unwrap();
    assert!(route == Route::Engine(id.clone()));
    let last = pending(reply);
    s.registration = id;
    assert!(s.call(Action::Cancel(last.clone())).unwrap() == Reply::Cancelled(last));
}

#[test]
fn losing_the_peer_during_projection_cannot_publish_the_rotated_token() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, None);
    let id = admit(&s);
    let poll = s.hook(Action::Poll(id));
    let mut candidate = None;
    let result = f
        .service
        .observe(&f.settings, &poll, end(), |route, reply| {
            assert!(route.is_none());
            candidate = Some(pending(reply.clone()));
            let encoded = crate::socket::native::Reply::Hook {
                route: Route::Unbound,
                reply,
            }
            .encode(&Operation::Observe, &poll)?;
            f.register();
            Ok(encoded)
        });
    assert!(result.is_err());
    for action in [poll.action, Action::Cancel(candidate.unwrap())] {
        assert_eq!(
            native_hook(&f, &s.hook(action), Operation::Observe).err(),
            Some(Refusal::Conflict)
        );
    }
}

#[test]
fn one_wait_uses_the_last_slot_before_any_other_family_can_write() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, None);
    let hook = s.hook(s.wait());
    let reservations = (0..31)
        .map(|_| {
            f.service
                .observations
                .reserve(&f.settings, &hook, end())
                .unwrap()
        })
        .collect::<Vec<_>>();
    let wait = admit(&s);
    let mut hook = s.hook(s.wait());
    let prior = Prior::Expected(s.read(|tx, c| Ok(c.turn_stamp(tx)?.stamp(None))));
    let before = f.service.writers[0].stats().submitted;
    for event in [
        Event::Stop {
            guarded: false,
            active: true,
        },
        Event::StopSlow { guarded: false },
    ] {
        let Action::Prepare(p) = &mut hook.action else {
            unreachable!()
        };
        p.event = event;
        p.generation = None;
        p.started_ms = hooks::now().unwrap();
        let op = Operation::Admit {
            engine: None,
            prior: prior.clone(),
        };
        assert_eq!(native_hook(&f, &hook, op).err(), Some(Refusal::Busy));
    }
    assert_eq!(f.service.writers[0].stats().submitted, before);
    let (route, cancelled) = native_hook(
        &f,
        &s.hook(Action::Cancel(wait.clone())),
        Operation::Observe,
    )
    .unwrap();
    assert!(route == Route::Unbound && cancelled == Reply::Cancelled(wait));
    assert_eq!(reservations.len(), 31);
}
