use super::*;

#[test]
fn paired_open_join_prepare_and_vote_use_the_original_root_and_generation() {
    let f = Fixture::new();
    f.schema();
    let root = f.root.clone();
    let settings = Mutex::new(None);
    serve(
        &f,
        8,
        move |n, request, server| match (n, request) {
            (1, Request::Stats) => peer(server),
            (
                2,
                Request::Native {
                    settings: s,
                    op: Operation::Preflight,
                    hook,
                },
            ) => {
                assert_eq!(s.root.as_os_str(), root.as_os_str());
                assert!(matches!(&hook.action, Action::Prepare(p) if p.generation.is_none()));
                *settings.lock().unwrap() = Some((s, hook));
                preflight(true)
            }
            (
                3,
                Request::HookOpen {
                    settings: s,
                    hook,
                    check,
                },
            ) => {
                use squeal_daemon::lifecycle::{OpenPrior, OpenTarget};
                assert!(matches!(
                    check.target(),
                    OpenTarget::Inactive { history: None }
                ));
                assert!(matches!(check.prior, OpenPrior::Absent(..)));
                assert!(settings.lock().unwrap().as_ref().unwrap().0 == s);
                assert_eq!(s.root, root);
                assert!(
                    matches!(hook.action,Lifecycle::Open{origin:Origin::Start{source:Some(ref src)},..} if src=="resume")
                );
                LifecycleReply::Opened(generation()).encode().unwrap()
            }
            (
                4,
                Request::Register {
                    settings: s,
                    replace: None,
                },
            ) => {
                assert!(settings.lock().unwrap().as_ref().unwrap().0 == s);
                object! {"registration"=>REG}
            }
            (5, Request::Stats) => stats(server, &root),
            (
                6,
                Request::Native {
                    settings: s,
                    op:
                        Operation::Admit {
                            engine: Some(registration),
                            prior: Prior::Paired,
                        },
                    hook,
                },
            ) => {
                assert_eq!(registration, REG);
                let (prior, mut expected) = settings.lock().unwrap().take().unwrap();
                assert!(s == prior);
                let Action::Prepare(p) = &mut expected.action else {
                    panic!()
                };
                p.generation = Some(generation());
                assert!(hook == expected);
                assert!(hook.session == "s" && hook.agent == "main");
                assert!(
                    matches!(hook.action, Action::Prepare(p) if p.command == "sq" && matches!(p.event, Event::Start { .. }))
                );
                admitted(held(generation(), Answer::Context("hello".into())))
            }
            (
                7,
                Request::Hook {
                    root: r,
                    registration,
                    hook,
                },
            ) => {
                assert_eq!(registration, REG);
                assert_eq!(r, root);
                assert!(hook.session == "s" && hook.agent == "main");
                vote(hook.action)
            }
            (8, Request::HookLifecycle { root: r, hook }) => {
                assert_eq!(r, root);
                assert!(matches!(
                    hook.action,
                    Lifecycle::EndSession { generation: None }
                ));
                LifecycleReply::Ended(1).encode().unwrap()
            }
            _ => panic!("unexpected call {n}"),
        },
        || {
            let out = f.run("codex", "session-start", event(&f.root, "resume"));
            assert!(out.status.success() && out.stderr.is_empty());
            assert_eq!(out.stdout,br#"{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"hello"}}"#);
            silent(f.run("codex", "session-end", event(Path::new("/"), "")));
        },
    );
}

#[test]
fn compact_uses_the_disposition_of_this_open_not_the_source_or_pin() {
    for kept in [false, true] {
        let f = Fixture::new();
        f.schema();
        let g = if kept {
            silent(f.run("codex", "session-start", event(&f.root, "startup")));
            fs::remove_file(f.file.with_file_name("launched")).unwrap();
            Generation(f.debt("main").unwrap().0)
        } else {
            generation()
        };
        serve(
            &f,
            6,
            {
                let root = f.root.clone();
                move |n, request, server| match (n, request) {
                    (1, Request::Stats) => peer(server),
                    (
                        2,
                        Request::Native {
                            op: Operation::Preflight,
                            ..
                        },
                    ) if kept => {
                        object! {"native"=>array!["preflight", true, array![&g.0,"0",Value::Null]]}
                    }
                    (
                        2,
                        Request::Native {
                            op: Operation::Preflight,
                            ..
                        },
                    ) => preflight(true),
                    (3, Request::HookOpen { hook, check, .. }) => {
                        assert!(hook.allows_kept());
                        if kept {
                            assert!(matches!(check.prior, squeal_daemon::lifecycle::OpenPrior::Present(p) if p.generation == g && p.turn == 0));
                            LifecycleReply::Kept(g.clone())
                        } else {
                            LifecycleReply::Opened(g.clone())
                        }
                        .encode()
                        .unwrap()
                    }
                    (5, Request::Stats) => stats(server, &root),
                    (4, Request::Register { replace: None, .. }) => object! {"registration"=>REG},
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
                        let p = match hook.action {
                            Action::PrepareKept(p) if kept => p,
                            Action::Prepare(p) if !kept => p,
                            _ => panic!("lost compact disposition"),
                        };
                        assert!(p.generation == Some(g.clone()));
                        assert!(
                            matches!(p.event, Event::Start {source:Some(src)} if src=="compact")
                        );
                        admitted(
                            Response::Answer {
                                generation: Some(g.clone()),
                                report: None,
                                answer: Answer::Silent,
                            }
                            .encode()
                            .unwrap(),
                        )
                    }
                    _ => panic!("unexpected call {n}"),
                }
            },
            || silent(f.run("codex", "session-start", event(&f.root, "compact"))),
        );
    }
}

#[test]
fn suppressed_launch_still_collects_and_votes_on_the_peer_epoch() {
    let f = Fixture::new();
    f.schema();
    let epoch = format!("h{REG}");
    serve(
        &f,
        6,
        move |n, req, server| match (n, req) {
            (1 | 4, Request::Stats) => peer(server),
            (
                2,
                Request::Native {
                    op: Operation::Preflight,
                    ..
                },
            ) => preflight(false),
            (3, Request::HookOpen { .. }) => LifecycleReply::Opened(generation()).encode().unwrap(),
            (
                5,
                Request::Native {
                    op:
                        Operation::Admit {
                            engine: None,
                            prior: Prior::Paired,
                        },
                    hook,
                    ..
                },
            ) => {
                assert!(
                    matches!(hook.action, Action::Prepare(p) if p.generation == Some(generation()))
                );
                object! {"native"=>array!["admit", &epoch, held(generation(), Answer::Context("stopped".into()))]}
            }
            (
                6,
                Request::Native {
                    op: Operation::Control { epoch: id },
                    hook,
                    ..
                },
            ) => {
                assert_eq!(id, epoch);
                object! {"native"=>array!["control", &epoch, vote(hook.action)]}
            }
            _ => panic!("unexpected call {n}"),
        },
        || {
            let out = f.run("codex", "session-start", event(&f.root, "resume"));
            assert!(out.status.success() && out.stderr.is_empty());
            assert_eq!(out.stdout,br#"{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"stopped"}}"#);
        },
    );
}

#[test]
fn active_engine_turnover_ends_the_route_before_admission() {
    let f = Fixture::new();
    f.schema();
    let root = f.root.clone();
    serve(
        &f,
        3,
        move |n, req, server| match (n, req) {
            (1, Request::Stats) => stats(server, &root),
            (
                2,
                Request::Native {
                    op: Operation::EnginePreflight(id),
                    ..
                },
            ) if id == REG => preflight(false),
            (3, Request::Stats) => {
                let row = stats(server, &root)["roots"][0].clone();
                object! {"server"=>server, "roots"=>array![with(row,"registration","e".repeat(32))]}
            }
            _ => panic!("unexpected call {n}"),
        },
        || silent(f.run("codex", "post-tool-use", event(&f.root, ""))),
    );
}

#[path = "checked.rs"]
mod checked;
