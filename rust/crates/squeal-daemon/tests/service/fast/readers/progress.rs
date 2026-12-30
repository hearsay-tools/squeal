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

#[test]
#[ignore = "requires paired Node executables"]
fn review1176_no_op_and_reader_batches_do_not_claim_the_next_edit() {
    for who in [Harness::ClaudeCode, Harness::Codex] {
        for tool in ["reader", "editor", "shell", "unknown-tool"] {
            let c = Case::readers(who, BLOCKS);
            let tool = match (tool, who) {
                ("reader", Harness::ClaudeCode) => "Read",
                ("reader", _) => continue, // Codex has no trusted reader tool names.
                ("editor", Harness::Codex) => "apply_patch",
                ("editor", _) => "Edit",
                ("shell", Harness::Codex) => "exec_command",
                ("shell", _) => "Bash",
                (name, _) => name,
            };
            c.before("main", tool);
            c.after("main", false); // The allowed call made no change.
            c.ran("fixture broke it after the empty batch", true);
            let failed = c.after("main", false).expect("failure remains news");
            assert!(failed.contains("PASS -> FAIL"), "{who:?} {tool}: {failed}");
            assert!(
                !failed.contains("your edit"),
                "no-op claimed later edit: {failed}"
            );
            assert!(c.after("main", false).is_none(), "failure is once");
            c.ran("fixture fixed it", false);
            let fixed = c.after("main", false).expect("recovery remains news");
            assert!(fixed.contains("FAIL -> PASS"), "{who:?} {tool}: {fixed}");
            assert!(
                !fixed.contains("your edit"),
                "no-op claimed later fix: {fixed}"
            );
            assert!(c.after("main", false).is_none(), "recovery is once");
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn review1176_denied_writer_does_not_claim_a_fixture_recovery() {
    for who in [Harness::ClaudeCode, Harness::Codex] {
        let c = Case::readers(who, r#""interrupt":{"onRegression":true}"#);
        c.ran("fixture broke it", true);
        let tool = if who == Harness::Codex {
            "apply_patch"
        } else {
            "Edit"
        };
        let denied = c
            .before("main", tool)
            .expect("the regression denies the edit");
        assert!(denied.contains("PASS -> FAIL"), "{who:?}: {denied}");
        assert!(
            denied.contains("not applied"),
            "the tool was denied: {denied}"
        );
        assert!(
            !denied.contains("your edit"),
            "denied call cannot own the break: {denied}"
        );
        c.after("main", false);
        c.ran("fixture fixed it after the denied call", false);
        let fixed = c.after("main", false).expect("recovery remains news");
        assert!(fixed.contains("FAIL -> PASS"), "{who:?}: {fixed}");
        assert!(
            !fixed.contains("your edit"),
            "denied call claimed fix: {fixed}"
        );
        assert!(c.after("main", false).is_none(), "recovery is once");
    }
}
