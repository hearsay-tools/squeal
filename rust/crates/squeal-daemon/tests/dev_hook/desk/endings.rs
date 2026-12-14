use super::*;
use squeal_daemon::socket::native::{Leave, Reply as Native, Stamp};

fn registered(f: &Fixture, host: &str, agent: &str) -> Stamp {
    f.schema();
    let mut payload = if host == "antigravity" {
        object! {"conversationId"=>"s", "cwd"=>f.root.to_str().unwrap(), "hookEventName"=>"SessionStart"}
    } else {
        event(&f.root, "startup")
    };
    if agent != "main" {
        payload = with(payload, "agent_id", agent);
    }
    silent(f.run(host, "session-start", payload));
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    Stamp {
        generation: Generation(f.debt(agent).unwrap().0),
        turn: 0,
        leave: None,
    }
}

#[test]
fn real_child_marks_once_before_launch_check_and_votes_on_suppressed_news() {
    for moved in [false, true] {
        let f = Fixture::new();
        let mut stamp = registered(&f, "codex", "sub");
        let original = stamp.clone();
        stamp.leave = Some(Leave {
            at: 100,
            nonce: "a".repeat(32),
        });
        let root = f.root.clone();
        serve(
            &f,
            if moved { 4 } else { 8 },
            move |n, req, server| match (n, req) {
                (1 | 3, Request::Stats) => peer(server),
                (2 | 4, Request::Native { settings, op, hook }) => {
                    assert_eq!(settings.root.as_os_str(), root.as_os_str());
                    assert!(hook.agent == "sub");
                    assert!(
                        matches!(&hook.action, Action::Prepare(p) if p.generation.is_none() && matches!(p.event, Event::SubagentStop { fork:false, active:true }))
                    );
                    let mut reply = stamp.clone();
                    if n == 2 {
                        assert!(
                            matches!(&op, Operation::Leave { engine: None, expected } if *expected == original)
                        );
                    } else {
                        assert!(op == Operation::Preflight);
                        reply.leave = None;
                        if moved {
                            reply.turn += 1;
                        }
                    }
                    Native::Prelude {
                        eligible: n == 4,
                        stamp: Some(reply),
                    }
                    .encode(&op, &hook)
                    .unwrap()
                }
                (
                    5,
                    Request::Register {
                        replace: None,
                        settings,
                    },
                ) => {
                    assert_eq!(settings.root.as_os_str(), root.as_os_str());
                    object! {"registration"=>REG}
                }
                (6, Request::Stats) => stats(server, &root),
                (
                    7,
                    Request::Native {
                        op:
                            Operation::Admit {
                                engine: Some(engine),
                                prior: Prior::Expected(prior),
                            },
                        hook,
                        ..
                    },
                ) => {
                    assert_eq!(engine, REG);
                    assert!(prior == stamp && hook.agent == "sub");
                    assert!(
                        matches!(hook.action, Action::Prepare(p) if p.generation.as_ref() == Some(&stamp.generation))
                    );
                    admitted(held(stamp.generation.clone(), Answer::Silent))
                }
                (
                    8,
                    Request::Hook {
                        hook, registration, ..
                    },
                ) => {
                    assert!(hook.agent == "sub" && registration == REG);
                    vote(hook.action)
                }
                _ => panic!("unexpected call {n}"),
            },
            || {
                let stop = with(event(&f.root, ""), "agent_id", "sub");
                silent(f.run(
                    "codex",
                    "subagent-stop",
                    with(stop, "stop_hook_active", true),
                ));
            },
        );
    }
}

#[test]
fn quiet_interrupt_and_fork_compare_local_turn_without_preflight() {
    for (host, entry, agent) in [
        ("codex", "stop", "main"),
        ("codex", "interrupt", "main"),
        ("antigravity", "stop", "main"),
        ("claude-code", "stop", "sub"),
    ] {
        let f = Fixture::new();
        let stamp = registered(&f, host, agent);
        let payload = if host == "antigravity" {
            object! {"conversationId"=>"s", "cwd"=>f.root.to_str().unwrap(), "hookEventName"=>"Stop", "fullyIdle"=>false}
        } else if agent == "sub" {
            with(
                with(event(&f.root, ""), "agent_id", "sub"),
                "agent_type",
                "",
            )
        } else {
            with(event(&f.root, ""), "stop_hook_active", true)
        };
        serve(
            &f,
            2,
            move |n, req, server| match (n, req) {
                (1, Request::Stats) => peer(server),
                (
                    2,
                    Request::Native {
                        op:
                            Operation::Admit {
                                engine: None,
                                prior: Prior::Expected(prior),
                            },
                        hook,
                        ..
                    },
                ) => {
                    assert!(prior == stamp && hook.agent == agent);
                    let Action::Prepare(p) = hook.action else {
                        panic!()
                    };
                    assert!(p.generation.is_none());
                    assert!(matches!(
                        (host, entry, p.event),
                        (
                            "claude-code",
                            "stop",
                            Event::SubagentStop { fork: true, .. }
                        ) | ("antigravity", "stop", Event::Stop { guarded: true, .. })
                            | ("codex", "interrupt", Event::Interrupt)
                            | (
                                "codex",
                                "stop",
                                Event::Stop {
                                    active: true,
                                    guarded: false
                                }
                            )
                    ));
                    let reply = Response::Answer {
                        generation: Some(stamp.generation.clone()),
                        report: None,
                        answer: Answer::Silent,
                    };
                    object! {"native"=>array!["admit", format!("h{REG}"), reply.encode().unwrap()]}
                }
                _ => panic!("unexpected call {n}"),
            },
            || silent(f.run(host, entry, payload)),
        );
    }
}

#[test]
fn active_claude_fast_checks_launch_but_missing_slow_does_not_contact_engine() {
    let f = Fixture::new();
    f.schema();
    let root = f.root.clone();
    serve(
        &f,
        4,
        move |n, req, server| match (n, req) {
            (1 | 3, Request::Stats) => stats(server, &root),
            (
                2,
                Request::Native {
                    op: Operation::EnginePreflight(id),
                    ..
                },
            ) if id == REG => preflight(false),
            (
                4,
                Request::Native {
                    op:
                        Operation::Admit {
                            engine: Some(id),
                            prior: Prior::Missing,
                        },
                    hook,
                    ..
                },
            ) => {
                assert_eq!(id, REG);
                assert!(
                    matches!(hook.action, Action::Prepare(p) if matches!(p.event,Event::Stop{active:true,guarded:false}))
                );
                admitted(Response::Miss.encode().unwrap())
            }
            _ => panic!("unexpected call {n}"),
        },
        || {
            for entry in ["stop", "stop-slow"] {
                silent(f.run(
                    "claude-code",
                    entry,
                    with(event(&f.root, ""), "stop_hook_active", true),
                ));
            }
        },
    );
}

#[test]
fn registered_claude_slow_admits_once_on_the_observed_turn() {
    let f = Fixture::new();
    let stamp = registered(&f, "claude-code", "main");
    let root = f.root.clone();
    serve(
        &f,
        2,
        move |n, req, server| match (n, req) {
            (1, Request::Stats) => stats(server, &root),
            (
                2,
                Request::Native {
                    op:
                        Operation::Admit {
                            engine: Some(id),
                            prior: Prior::Expected(prior),
                        },
                    hook,
                    ..
                },
            ) => {
                assert_eq!(id, REG);
                assert!(prior == stamp && hook.agent == "main");
                assert!(
                    matches!(hook.action, Action::Prepare(p) if p.generation.is_none() && matches!(p.event,Event::StopSlow{guarded:false}))
                );
                admitted(
                    Response::Answer {
                        generation: Some(stamp.generation.clone()),
                        report: None,
                        answer: Answer::Silent,
                    }
                    .encode()
                    .unwrap(),
                )
            }
            _ => panic!("unexpected call {n}"),
        },
        || {
            silent(f.run(
                "claude-code",
                "stop-slow",
                with(event(&f.root, ""), "stop_hook_active", true),
            ))
        },
    );
}
