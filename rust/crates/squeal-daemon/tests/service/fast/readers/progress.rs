use super::*;

// 032-1176: progress names a writer's own window, never a reader's neighbour.
#[test]
#[ignore = "requires paired Node executables"]
fn own_progress_is_scoped_to_tools_in_each_session_and_subagent() {
    for who in [Harness::ClaudeCode, Harness::Codex] {
        let c = Case::readers(who, BLOCKS);
        let emit = |session: &str, agent: &str, event: Event| {
            let mut hook = prepare(agent, None);
            hook.session = session.into();
            c.event(&mut hook, event);
            c.says(hook)
        };
        for session in ["A", "B"] {
            for agent in ["main", "child"] {
                let hook = Hook {
                    harness: who,
                    session: session.into(),
                    agent: agent.into(),
                    action: Lifecycle::Open {
                        process: None,
                        origin: Origin::Start { source: None },
                    },
                };
                let reply =
                    c.f.service
                        .dispatch(
                            Request::HookLifecycle {
                                root: c.f.settings.root.clone(),
                                hook,
                            },
                            end(),
                        )
                        .unwrap();
                let LifecycleReply::Opened(generation) = LifecycleReply::decode(&reply).unwrap()
                else {
                    panic!("expected registration");
                };
                let mut start = prepare(agent, Some(generation));
                start.session = session.into();
                c.event(
                    &mut start,
                    if agent == "main" {
                        Event::Start { source: None }
                    } else {
                        Event::SubagentStart { source: None }
                    },
                );
                c.says(start);
            }
        }
        let before = |session, agent, tool: &str| {
            emit(
                session,
                agent,
                Event::Before {
                    tool: tool.into(),
                    command: (tool == "Bash").then(|| "true".into()),
                    cwd: c.f.settings.root.to_str().unwrap().into(),
                    stays: false,
                },
            );
        };
        let after = |session, agent| {
            emit(
                session,
                agent,
                match who {
                    Harness::Codex => Event::PostToolUse,
                    _ => Event::PostToolBatch { edited: false },
                },
            )
        };
        let progress = |text: Option<String>| text.is_some_and(|s| s.contains("your edit"));
        let saw = |text: Option<String>| text.is_some_and(|s| s.contains("Squeal saw your edit"));
        let edit = if who == Harness::Codex {
            "apply_patch"
        } else {
            "Edit"
        };
        // B has used only known readers (Codex supplies no such tool names:
        // its post-only read boundary makes no claim to a writer).
        for agent in ["main", "child"] {
            before("A", agent, edit);
            if who == Harness::ClaudeCode {
                before("B", agent, "Read");
            }
        }
        c.writes("A edited", false);
        c.settled(false);
        for agent in ["main", "child"] {
            assert!(!progress(after("B", agent)));
            assert!(saw(after("A", agent)), "fresh writer {who:?} {agent}");
            assert!(!saw(after("A", agent)), "saw is once per session");
        }
        // A non-writing shell command is nevertheless a possible writer.
        for agent in ["main", "child"] {
            before("A", agent, edit);
            before("B", agent, "Bash");
        }
        c.writes("both may write", false);
        c.settled(false);
        for session in ["A", "B"] {
            for agent in ["main", "child"] {
                assert!(
                    saw(after(session, agent)) == (session == "B"),
                    "only B is a fresh writer: {who:?} {session} {agent}"
                );
            }
        }
        // Both editors own the next window, but neither repeats the first
        // edit's reassurance. On-time passes are otherwise silent (005 D6).
        for session in ["A", "B"] {
            for agent in ["main", "child"] {
                before(session, agent, edit);
            }
        }
        c.writes("both edited", false);
        c.settled(false);
        for session in ["A", "B"] {
            for agent in ["main", "child"] {
                assert!(
                    !saw(after(session, agent)),
                    "both have already heard saw: {who:?} {session} {agent}"
                );
            }
        }
        // A previous writer does not own every future change.
        for agent in ["main", "child"] {
            before("A", agent, "unknown-tool");
        }
        c.writes("A again", false);
        c.settled(false);
        for agent in ["main", "child"] {
            assert!(!progress(after("B", agent)));
            assert!(!saw(after("A", agent)));
        }
    }
}
