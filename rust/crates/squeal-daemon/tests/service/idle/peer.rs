use super::*;
use crate::service::hooks::peer_idle::{IdleInput, IdleResume};
use crate::socket::native::Route;

fn start(s: &Session<'_>, hook: &Hook) -> IdleInput {
    let stamp = s.read(|tx, c| Ok(c.turn_stamp(tx)?.stamp(None)));
    IdleInput::expected(hook, &stamp).unwrap()
}

fn delayed(s: &Session<'_>, hook: &Hook, input: IdleInput) -> IdleResume {
    let Continue((state, retry)) =
        s.f.service
            .peer_idle(
                &s.f.settings,
                hook,
                input,
                None,
                end(),
                || panic!("quiet poll won"),
                |_, _| unreachable!(),
            )
            .unwrap()
    else {
        panic!("expected delay")
    };
    assert_eq!(retry, 250);
    assert!(state.retention().unwrap() >= 66);
    state
}

#[test]
fn cancellation_wins_before_rekey_trim() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let hook = s.hook(s.wait());
    let state = delayed(&s, &hook, start(&s, &hook));
    sql(&f, "UPDATE main.test_file_keys SET key='L'");
    let result = f.service.peer_idle(
        &f.settings,
        &hook,
        IdleInput::Resume(state),
        None,
        end(),
        || false,
        |_, _| unreachable!(),
    );
    assert!(matches!(result, Err(Refusal::Conflict)));
    assert_eq!(s.idle().unwrap().owed, at_k().owed);
}

#[test]
fn claim_rereads_before_wake_and_a_witnessed_rekey_cannot_revive() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let hook = s.hook(s.wait());
    let state = delayed(&s, &hook, start(&s, &hook));
    sql(&f, RED);
    let Continue((state, _)) = f
        .service
        .peer_idle(
            &f.settings,
            &hook,
            IdleInput::Resume(state),
            None,
            end(),
            || {
                sql(&f, "UPDATE main.test_file_keys SET key='L'");
                true
            },
            |_, _| unreachable!(),
        )
        .unwrap()
    else {
        panic!()
    };
    assert!(s.idle().unwrap().owed.is_empty());
    sql(&f, "UPDATE main.test_file_keys SET key='K'");
    delayed(&s, &hook, IdleInput::Resume(state));
}

#[test]
fn original_timeout_not_grace_decides_seen_instead_of_red() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let hook = s.hook(s.action(Event::Wait { timeout_ms: 12_000 }, 11_000));
    let first = start(&s, &hook);
    let expiry = first.expiry();
    let state = delayed(&s, &hook, first);
    let input = IdleInput::Resume(state);
    assert_eq!(expiry, input.expiry());
    sql(&f, RED);
    let contact = s.contact();
    thread::sleep((expiry - Duration::from_secs(2)).saturating_duration_since(Instant::now()));
    let cancelled = f.service.peer_idle(
        &f.settings,
        &hook,
        start(&s, &hook),
        None,
        end(),
        || false,
        |_, _| unreachable!(),
    );
    assert!(matches!(cancelled, Err(Refusal::Conflict)));
    assert_eq!(s.contact(), contact);
    let result = f
        .service
        .peer_idle(
            &f.settings,
            &hook,
            input,
            None,
            end(),
            || true,
            |route, reply| {
                assert!(matches!(route, Some(Route::History(_))));
                assert!(matches!(
                    reply,
                    Reply::Answer {
                        report: None,
                        answer: Answer::Silent,
                        ..
                    }
                ));
                Ok(object! {})
            },
        )
        .unwrap();
    assert!(matches!(result, Break(_)));
    assert!(s.contact().0 > contact.0);
    assert_eq!(s.contact().1, contact.1);
    assert_eq!(s.idle().unwrap().owed, at_k().owed);
    let late = s.hook(s.action(Event::Wait { timeout_ms: 12_000 }, 14_001));
    let stamp = s.read(|tx, c| Ok(c.turn_stamp(tx)?.stamp(None)));
    assert!(IdleInput::expected(&late, &stamp).is_err());
}

#[test]
fn changed_policy_epoch_turn_or_generation_cannot_continue() {
    for change in ["policy", "epoch", "turn", "generation"] {
        let f = Fixture::new();
        let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
        let mut hook = s.hook(s.wait());
        let Action::Prepare(p) = &mut hook.action else {
            panic!()
        };
        p.generation = None; // Only the stored Expected can catch a new g.
        let state = delayed(&s, &hook, start(&s, &hook));
        match change {
            "policy" => fs::write(
                f.settings.root.join("squeal.config.json"),
                r#"{"stop":{"waitMs":10}}"#,
            )
            .unwrap(),
            "epoch" => {
                let id = f.register();
                f.service.unregister(&f.settings.root, &id, end()).unwrap();
            }
            "turn" => peer(&f, &hook, None, |ctx| {
                hooks::drive::immediate(ctx, settlement::Action::Prompt, |_| Ok(true)).map(|_| ())
            })
            .unwrap(),
            _ => assert!(open(&f.service, &f.settings) != s.who.action),
        }
        assert!(
            matches!(
                f.service.peer_idle(
                    &f.settings,
                    &hook,
                    IdleInput::Resume(state),
                    None,
                    end(),
                    || panic!("lost fence"),
                    |_, _| unreachable!()
                ),
                Err(Refusal::Conflict)
            ),
            "{change}"
        );
    }
}

#[test]
fn peer_wake_retains_the_exact_owner_for_the_vote() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let hook = s.hook(s.wait());
    let state = delayed(&s, &hook, start(&s, &hook));
    sql(&f, RED);
    let mut vote = None;
    let result = f
        .service
        .peer_idle(
            &f.settings,
            &hook,
            IdleInput::Resume(state),
            None,
            end(),
            || true,
            |route, reply| {
                let (
                    Some(Route::History(epoch)),
                    Reply::Answer {
                        report: Some(report),
                        answer: Answer::Wake(_),
                        ..
                    },
                ) = (route, reply)
                else {
                    panic!()
                };
                vote = Some((
                    epoch,
                    s.hook(Action::Verdict {
                        report,
                        accepted: true,
                    }),
                ));
                Ok(object! {})
            },
        )
        .unwrap();
    assert!(matches!(result, Break(_)));
    assert!(s.idle().is_some());
    let (epoch, vote) = vote.unwrap();
    HistoryAccess(&f.service)
        .admit(
            &f.settings,
            &vote,
            HistoryRequest::Bound(&epoch),
            end(),
            |h| Ok(hooks::drive(h.call()?, &vote)?.encode()?),
        )
        .unwrap();
    assert!(s.idle().is_none());
}

#[path = "arrival.rs"]
mod arrival;

#[path = "checkout.rs"]
mod checkout;

#[path = "dispatch.rs"]
mod dispatch;
