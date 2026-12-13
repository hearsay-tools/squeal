use super::*;

#[test]
fn a_ready_socket_is_not_a_prior_store() {
    let f = Fixture::new();
    serve(
        &f,
        3,
        |n, req, server| match (n, req) {
            (1, Request::Stats) => peer(server),
            (
                2,
                Request::Native {
                    op: Operation::Preflight,
                    ..
                },
            ) => preflight(true),
            (3, Request::Register { replace: None, .. }) => object! {"registration"=>REG},
            _ => panic!("unexpected call {n}"),
        },
        || {
            silent(f.run("codex", "session-start", event(&f.root, "startup")));
            silent(f.run("codex", "session-end", event(&f.root, "")));
        },
    );
}

#[test]
fn a_child_cannot_end_the_session_or_create_a_registration_on_stop() {
    let f = Fixture::new();
    f.schema();
    let child = with(event(&f.root, ""), "agent_id", "child");
    serve(
        &f,
        0,
        |_, _, _| panic!("unexpected call"),
        || {
            silent(f.run("codex", "session-end", child.clone()));
            silent(f.run("codex", "subagent-stop", child));
        },
    );
}

#[test]
fn first_invocation_opens_in_turn_and_pairs_the_generation() {
    let f = Fixture::new();
    f.schema();
    let root = f.root.clone();
    serve(
        &f,
        6,
        move |n, request, server| match (n, request) {
            (1, Request::Stats) => peer(server),
            (
                2,
                Request::Native {
                    op: Operation::Preflight,
                    ..
                },
            ) => preflight(true),
            (3, Request::HookOpen { hook, .. }) => {
                assert!(matches!(
                    hook.action,
                    Lifecycle::Open {
                        origin: Origin::InTurn { primed: false },
                        ..
                    }
                ));
                LifecycleReply::Opened(generation()).encode().unwrap()
            }
            (4, Request::Register { replace: None, .. }) => object! {"registration"=>REG},
            (5, Request::Stats) => stats(server, &root),
            (
                6,
                Request::Native {
                    op:
                        Operation::Admit {
                            engine: Some(registration),
                            prior: Prior::Paired,
                        },
                    hook,
                    ..
                },
            ) => {
                assert_eq!(registration, REG);
                let Action::Prepare(p) = hook.action else {
                    panic!()
                };
                assert!(
                    p.generation == Some(generation())
                        && matches!(p.event, Event::PreInvocation { first: true })
                );
                admitted(Response::Miss.encode().unwrap())
            }
            _ => panic!("unexpected call {n}"),
        },
        || {
            let payload = object! {"conversationId"=>"s", "cwd"=>f.root.to_str().unwrap(),
            "invocationNum"=>0, "hookEventName"=>"PreInvocation"};
            silent(f.run("antigravity", "pre-invocation", payload));
        },
    );
}

#[test]
fn existing_prompt_uses_history_or_the_exact_active_root_without_launch() {
    let f = Fixture::new();
    f.schema();
    silent(f.run("codex", "session-start", event(&f.root, "startup")));
    let g = Generation(f.debt("main").unwrap().0);
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    let root = f.root.clone();
    serve(
        &f,
        6,
        move |n, request, server| match (n, request) {
            (1, Request::Stats) => stats(server, Path::new("/")),
            (3, Request::Stats) => stats("wrong", &root),
            (4, Request::Stats) => {
                let row = stats(server, &root)["roots"][0].clone();
                object! {"server"=>server, "roots"=>array![with(row,"phase","retiring")]}
            }
            (5, Request::Stats) => stats(server, &root),
            (
                2 | 6,
                Request::Native {
                    settings,
                    op:
                        Operation::Admit {
                            engine,
                            prior: Prior::Expected(stamp),
                        },
                    hook,
                },
            ) => {
                assert_eq!(settings.root.as_os_str(), root.as_os_str());
                assert_eq!(engine.as_deref(), (n == 6).then_some(REG));
                assert!(stamp.generation == g && stamp.turn == 0 && stamp.leave.is_none());
                let Action::Prepare(p) = hook.action else {
                    panic!()
                };
                assert!(
                    p.generation.is_none()
                        && matches!(p.event, Event::Prompt { interactive: true })
                );
                let id = engine.unwrap_or_else(|| format!("h{REG}"));
                object! {"native"=>array!["admit", id, Response::Miss.encode().unwrap()]}
            }
            _ => panic!("unexpected call {n}"),
        },
        || {
            for _ in 0..4 {
                silent(f.run("codex", "user-prompt-submit", event(&f.root, "")));
            }
        },
    );
}

#[test]
fn unattended_missing_prompt_is_silent_and_tool_joins_before_prepare() {
    let mut f = Fixture::new();
    f.schema();
    f.config = with(
        f.config,
        "env",
        object! {"CLAUDE_CODE_ENTRYPOINT"=>"sdk-cli"},
    );
    f.save();
    serve(
        &f,
        5,
        {
            let root = f.root.clone();
            move |n, request, server| match (n, request) {
                (1, Request::Stats) => peer(server),
                (
                    2,
                    Request::Native {
                        op: Operation::Preflight,
                        hook,
                        ..
                    },
                ) => {
                    assert!(
                        matches!(hook.action, Action::Prepare(p) if matches!(p.event,Event::PostToolBatch {edited:true}))
                    );
                    preflight(true)
                }
                (4, Request::Stats) => stats(server, &root),
                (3, Request::Register { replace: None, .. }) => object! {"registration"=>REG},
                (
                    5,
                    Request::Native {
                        op:
                            Operation::Admit {
                                engine: Some(registration),
                                prior: Prior::Missing,
                            },
                        hook,
                        ..
                    },
                ) => {
                    assert_eq!(registration, REG);
                    let Action::Prepare(p) = hook.action else {
                        panic!()
                    };
                    assert!(
                        p.generation.is_none()
                            && matches!(p.event, Event::PostToolBatch { edited: true })
                    );
                    admitted(Response::Miss.encode().unwrap())
                }
                _ => panic!("unexpected call {n}"),
            }
        },
        || {
            silent(f.run("claude-code", "user-prompt-submit", event(&f.root, "")));
            silent(f.run("claude-code", "post-tool-batch", event(&f.root, "")));
        },
    );
}

#[test]
fn waiter_timeout_during_grace_leaves_a_free_file_and_no_consumer() {
    let mut f = Fixture::new();
    f.schema();
    let opts = with(f.config["env"].clone(), "SQUEAL_WAITER_TIMEOUT_MS", "250");
    f.config = with(f.config, "env", opts);
    f.save();
    let start = Instant::now();
    silent(f.run("claude-code", "waiter", event(&f.root, "")));
    assert!((Duration::from_millis(240)..Duration::from_secs(3)).contains(&start.elapsed()));
    assert!(f.debt("main").is_none() && !f.marker("launched"));
    let key = f.key("main");
    assert_eq!(
        waiter_lock::state(&f.scratch, &key).unwrap(),
        waiter_lock::State::Free
    );
    waiter_lock::remove(&f.scratch, &key).unwrap();
}
