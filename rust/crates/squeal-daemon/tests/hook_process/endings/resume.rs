//! 032-1203: warm PreToolUse cannot spend a pending Post, even across a restart.
use super::*;
use squeal_daemon::socket::{self, Request};
use squeal_hooks::{Action, Event, Hook, Prepare};

fn before(pair: &Pair<'_>) -> Call {
    let input = inputs::bash("session", pair.roots[0].name(), "pwd");
    pair.native(0, ClaudeCode, "pre-tool-use", input, Capture)
}

fn post(pair: &Pair<'_>, sink: command::Sink) -> Call {
    let input = object! {
        "session_id" => "session", "hook_event_name" => "PostToolBatch",
        "cwd" => pair.roots[0].name(), "tool_calls" => array![object! {"tool_name" => "Read"}]
    };
    pair.native(0, ClaudeCode, "post-tool-batch", input, sink)
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn concurrent_resumes_and_posts_pay_each_agent_once() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let main = register(pair, ClaudeCode);
        starts(pair, ClaudeCode, "child");
        pair.child_edited();
        assert_eq!(call(pair, ClaudeCode, "child", "Read", || ()), "");
        assert_eq!(stdout(before(pair)), "");
        assert_eq!(stdout(post(pair, Capture)), "");
        for (rev, value, fail, expected) in [
            (1, "broken", 1, "PASS -> FAIL"),
            (2, "good", 0, "FAIL -> PASS"),
        ] {
            pair.roots[0].edit(value, "change");
            pair.produced(&d, 0, rev, fail);
            let prior = state(pair, &main);
            let calls = [before(pair), before(pair)];
            for call in calls {
                assert_eq!(stdout(call), "");
            }
            assert!(state(pair, &main).stamp == prior.stamp);
            assert_eq!(state(pair, &main).delivered, prior.delivered);
            let child = call(pair, ClaudeCode, "child", "Read", || ());
            assert_eq!(child.matches(expected).count(), 1, "{child}");
            assert_eq!(call(pair, ClaudeCode, "child", "Read", || ()), "");
            assert_eq!(state(pair, &main).delivered, prior.delivered);
            let outputs = [post(pair, Capture), post(pair, Capture)].map(stdout);
            let message = outputs.concat();
            assert_eq!(message.matches(expected).count(), 1, "{outputs:?}");
            assert_eq!(state(pair, &main).revision, rev);
            assert_eq!(stdout(before(pair)), "");
            assert_eq!(stdout(post(pair, Capture)), "");
        }
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn a_lost_post_survives_shutdown_but_not_a_vote_on_the_new_server() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let main = register(pair, ClaudeCode);
        assert_eq!(stdout(before(pair)), "");
        let by = || Instant::now() + Duration::from_secs(3);
        let original = socket::ping(pair.scratch, by()).unwrap();
        let root = &pair.roots[0];
        let request = Request::Hook {
            root: root.path.clone(),
            registration: root.reg.clone(),
            hook: Hook {
                harness: ClaudeCode,
                session: "session".into(),
                agent: "main".into(),
                action: Action::Prepare(Box::new(Prepare {
                    generation: Some(main.generation().clone()),
                    started_ms: 1,
                    process: None,
                    command: "squeal".into(),
                    skill: None,
                    event: Event::Before {
                        tool: "Read".into(),
                        command: None,
                        cwd: root.name().into(),
                        stays: false,
                    },
                })),
            },
        };
        root.edit("broken", "before shutdown");
        pair.produced(&d, 0, 1, 1);
        let prior = state(pair, &main);
        let lost = post(pair, Broken).finish();
        assert_eq!((lost.code, lost.err.as_str()), (0, ""));
        assert!(state(pair, &main) == prior);
        pair.shutdown(d);
        assert!(socket::call(pair.scratch, &original, &request, by()).is_err());
        let d = restart(pair, ClaudeCode, 2);
        pair.roots[0].until(&d.server, |v| {
            v["files"][0]["current"].as_bool() == Some(true) && v["files"][0]["known"]["fail"] == 1
        });
        assert!(socket::call(pair.scratch, &original, &request, by()).is_err());
        // Simulate a different build's greeting at the same endpoint.
        let mut other = socket::ping(pair.scratch, by()).unwrap();
        other.version.push_str("-other");
        assert!(
            matches!(socket::call(pair.scratch, &other, &request, by()), Err(e) if e.kind() == io::ErrorKind::InvalidInput)
        );
        assert_eq!(stdout(before(pair)), "");
        let text = stdout(post(pair, Capture));
        assert_eq!(text.matches("PASS -> FAIL").count(), 1, "{text}");
        delivered(pair, &main, &prior);
        assert_eq!(stdout(post(pair, Capture)), "");
        pair.shutdown(d);
        let d = restart(pair, ClaudeCode, 3);
        pair.roots[0].until(&d.server, |v| {
            v["files"][0]["current"].as_bool() == Some(true)
        });
        assert_eq!(stdout(before(pair)), "");
        assert_eq!(stdout(post(pair, Capture)), "");
        pair.shutdown(d);
    });
}
