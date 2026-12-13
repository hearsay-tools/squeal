use super::*;

#[test]
fn a_bound_history_poll_cannot_switch_to_an_engine() {
    let op = Op::Control { epoch: history() };
    let mut poll = slow();
    poll.harness = Harness::Codex;
    poll.action = Action::Poll(WaitId(format!("w{}", "ab".repeat(16))));
    let encode = |r| success(r, pending("cd")).encode(&op, &poll).map(|_| ());
    assert_eq!(encode(Route::History(history())), Ok(()));
    assert_eq!(
        encode(Route::Engine("ef".repeat(16))),
        Err(Refusal::Invalid)
    );
}

#[test]
fn an_inactive_registered_slow_can_start_unbound() {
    let value = object! {"native" => array!["admit", "unbound", pending("ab").encode().unwrap()]};
    let op = admit(Prior::Expected(stamp(false)));
    assert!(Response::decode(&op, &slow(), &value).is_ok());
}

fn terminal() -> H {
    H::Answer {
        generation: Some(generation()),
        report: None,
        answer: Answer::Silent,
    }
}

#[test]
fn registered_observation_requires_an_inactive_target_and_matching_family() {
    let fast = prepare(Event::Stop {
        active: true,
        guarded: false,
    });
    let wait = prepare(Event::Wait { timeout_ms: 100 });
    let expected = admit(Prior::Expected(stamp(false)));
    let marked = admit(Prior::Expected(stamp(true)));
    let unbound = success(Route::Unbound, pending("ab"));
    for hook in [fast.clone(), wait.clone(), slow()] {
        assert!(unbound.encode(&expected, &hook).is_ok());
        assert!(
            success(Route::Unbound, terminal())
                .encode(&expected, &hook)
                .is_err()
        );
        assert!(
            success(Route::Unbound, H::Miss)
                .encode(&expected, &hook)
                .is_err()
        );
    }
    assert!(unbound.encode(&marked, &child(false)).is_ok());
    let engine = Op::Admit {
        engine: Some("ac".repeat(16)),
        prior: Prior::Expected(stamp(false)),
    };
    assert!(unbound.encode(&engine, &slow()).is_err());
    for hook in [
        prompt(),
        child(true),
        Hook {
            agent: "child".into(),
            ..slow()
        },
        Hook {
            harness: Harness::Codex,
            ..wait
        },
        prepare(Event::StopSlow { guarded: true }),
        prepare(Event::Stop {
            active: false,
            guarded: true,
        }),
    ] {
        assert!(unbound.encode(&expected, &hook).is_err());
    }
}

#[test]
fn observe_rotates_or_binds_but_never_returns_a_held_unbound_report() {
    let old = WaitId(format!("w{}", "ab".repeat(16)));
    let poll = Hook {
        action: Action::Poll(old.clone()),
        ..slow()
    };
    let cancel = Hook {
        action: Action::Cancel(old.clone()),
        ..slow()
    };
    let engine = Route::Engine("ef".repeat(16));
    let peer = Route::History(history());
    let echo = H::Cancelled(old);
    let accepts =
        |hook: &Hook, route, reply| success(route, reply).encode(&Op::Observe, hook).is_ok();
    assert!(accepts(&poll, Route::Unbound, pending("cd")));
    assert!(accepts(&poll, engine.clone(), pending("cd")));
    assert!(accepts(&poll, engine.clone(), terminal()));
    assert!(accepts(&poll, peer.clone(), terminal()));
    let fast_only = H::Answer {
        generation: Some(generation()),
        report: None,
        answer: Answer::Context("only Fast".into()),
    };
    assert!(accepts(&poll, peer.clone(), fast_only.clone()));
    assert!(!accepts(&poll, engine.clone(), fast_only));
    assert!(accepts(&cancel, Route::Unbound, echo.clone()));
    assert!(!accepts(
        &cancel,
        Route::Unbound,
        H::Cancelled(WaitId(format!("w{}", "cd".repeat(16))))
    ));
    assert!(!accepts(&vote(true), Route::Unbound, pending("cd")));
    assert!(!accepts(&slow(), Route::Unbound, pending("cd")));
    assert!(!accepts(&poll, Route::Unbound, terminal()));
    assert!(!accepts(&poll, peer.clone(), pending("cd")));
    assert!(!accepts(&cancel, peer.clone(), echo.clone()));
    assert!(!accepts(&cancel, engine.clone(), echo.clone()));
    assert!(!accepts(&poll, Route::Private, terminal()));
    for route in [Route::Unbound, engine, peer] {
        assert!(!accepts(&poll, route.clone(), pending("ab")));
        assert!(!accepts(&poll, route.clone(), echo.clone()));
        assert!(!accepts(&poll, route.clone(), H::Miss));
        assert!(!accepts(&cancel, route, pending("cd")));
    }
}

#[test]
fn only_an_eligible_missing_main_fast_can_start_unbound() {
    use squeal_hooks::stop::{self, Entry};
    let unbound = success(Route::Unbound, pending("ab"));
    let missing = admit(Prior::Missing);
    let engine = Op::Admit {
        engine: Some("ac".repeat(16)),
        prior: Prior::Missing,
    };
    for harness in [Harness::ClaudeCode, Harness::Codex, Harness::Antigravity] {
        for active in [false, true] {
            let event = Event::Stop {
                active,
                guarded: false,
            };
            let eligible = matches!(
                stop::enter(harness, &event, false, 0, 123, 0.),
                Entry::Fast(_)
            );
            let hook = Hook {
                harness,
                ..prepare(event)
            };
            assert_eq!(unbound.encode(&missing, &hook).is_ok(), eligible);
            assert!(unbound.encode(&engine, &hook).is_err());
            let child = Hook {
                agent: "child".into(),
                ..hook
            };
            assert!(unbound.encode(&missing, &child).is_err());
        }
    }
    for hook in [
        prompt(),
        child(false),
        child(true),
        slow(),
        prepare(Event::Wait { timeout_ms: 100 }),
        Hook {
            harness: Harness::Antigravity,
            ..prepare(Event::Stop {
                active: false,
                guarded: true,
            })
        },
    ] {
        assert!(unbound.encode(&missing, &hook).is_err());
    }
}

#[test]
fn immediate_first_fast_requires_history_generation_without_a_report() {
    let hook = prepare(Event::Stop {
        active: true,
        guarded: false,
    });
    let op = admit(Prior::Missing);
    let check = |route, reply| success(route, reply).encode(&op, &hook).is_ok();
    let peer = Route::History(history());
    assert!(check(peer.clone(), terminal()));
    for route in [
        Route::Unbound,
        Route::Private,
        Route::Engine("ac".repeat(16)),
    ] {
        assert!(!check(route, terminal()));
    }
    for reply in [
        pending("ab"),
        H::Answer {
            generation: None,
            report: None,
            answer: Answer::Silent,
        },
        H::Answer {
            generation: Some(generation()),
            report: Some(ReportId(format!("r{}", "cd".repeat(16)))),
            answer: Answer::Context("held".into()),
        },
        H::Answer {
            generation: Some(generation()),
            report: None,
            answer: Answer::Wake("wrong family".into()),
        },
    ] {
        assert!(!check(peer.clone(), reply));
    }
}
