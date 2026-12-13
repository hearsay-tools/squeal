use super::*;

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn suppressed_child_news_unregisters_only_the_child() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let main = register(pair, Codex);
        let child = |name: &str| {
            object! {
                "cwd"=>pair.roots[0].name(), "hook_event_name"=>name,
                "session_id"=>"session", "agent_id"=>"child"
            }
        };
        let output =
            stdout(pair.native(0, Codex, "subagent-start", child("SubagentStart"), Capture));
        let json = parse(&output).unwrap();
        assert_eq!(json["hookSpecificOutput"]["hookEventName"], "SubagentStart");
        let key = pair.key(0, "session", "child");
        let pin = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            let pin = key.resolve(tx)?.unwrap();
            assert!(pin.read(tx, Slot::RegistrationOwed)?.stored().is_none());
            Ok(pin)
        })
        .unwrap();
        pair.roots[0].edit("broken", "child");
        pair.produced(&d, 0, 1, 1);
        let parent = state(pair, &main);
        assert!(!state(pair, &pin).told_failure);
        assert_eq!(
            stdout(pair.native(0, Codex, "subagent-stop", child("SubagentStop"), Capture)),
            ""
        );
        writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            assert!(key.resolve(tx)?.is_none() && key.registration(tx)?.is_none());
            Ok(())
        })
        .unwrap();
        assert!(state(pair, &main) == parent);
        assert_eq!(
            stdout(prompt(pair, Codex)),
            context_json(Codex, "UserPromptSubmit", &failure('.'))
        );
        delivered(pair, &main, &parent);
        assert_eq!(stdout(prompt(pair, Codex)), "");
        pair.shutdown(d);
    });
}
