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
                c.f.service
                    .dispatch(
                        Request::HookLifecycle {
                            root: c.f.settings.root.clone(),
                            hook,
                        },
                        end(),
                    )
                    .unwrap();
                emit(
                    session,
                    agent,
                    if agent == "main" {
                        Event::Start { source: None }
                    } else {
                        Event::SubagentStart { source: None }
                    },
                );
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
            assert!(progress(after("A", agent)), "writer {who:?} {agent}");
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
                    progress(after(session, agent)),
                    "shell {who:?} {session} {agent}"
                );
            }
        }
        // Both editors, including their subagents, own the next window.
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
                    progress(after(session, agent)),
                    "both {who:?} {session} {agent}"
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
            assert!(progress(after("A", agent)));
        }
    }
}
