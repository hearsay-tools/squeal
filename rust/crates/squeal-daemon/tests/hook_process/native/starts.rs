use super::*;

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn header_debt() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        pair.roots[0].edit("good", "seed");
        pair.produced(&d, 0, 1, 0);
        pair.shutdown(d);
        let (d, first) = lost_start(pair, 2, "startup");
        current_at_one(pair, &d);
        let (entry, _, input) = X.post_input(pair);
        lost_live(pair, 0, Codex, entry, input);
        // Repeat seeds a live header but preserves the original offline registration.
        let repeated = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            let key = first.key();
            let pin = key.resolve(tx)?.unwrap();
            let owed = context::owed(tx, &pin)?.unwrap();
            assert!(owed.primer);
            assert!(matches!(owed.seed.header.daemon, Some(Daemon::Alive(_))));
            assert!(key.registration(tx)?.unwrap()["scanned"].is_null());
            assert!(pin.turn(tx)?.idle.is_none());
            Ok(pin)
        })
        .unwrap();
        assert!(first.generation() != repeated.generation());
        X.start(pair, "compact", PRIMER);
        writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            assert!(repeated.current(tx)?);
            assert!(context::owed(tx, &repeated)?.unwrap().primer);
            Ok(())
        })
        .unwrap();
        X.prompt(pair, &header(1, true));
        let paid = X.paid(pair, false, 1);
        assert!(paid.pin.generation() != repeated.generation());
        X.post(pair, "");
        X.prompt(pair, "");
        assert!(X.paid(pair, false, 1).pin == paid.pin);
        pair.shutdown(d);
        let (d, resume) = lost_start(pair, 3, "resume");
        assert!(resume.generation() != paid.pin.generation());
        current_at_one(pair, &d);
        X.post(pair, &header(1, false));
        let paid = X.paid(pair, false, 1);
        assert!(paid.pin.generation() != resume.generation());
        X.post(pair, "");
        X.post(pair, "");
        assert!(X.paid(pair, false, 1).pin == paid.pin);
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn fresh_then_kept_compact() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        for host in [C, X] {
            host.start(pair, "compact", &header(0, true));
        }
        pair.roots[0].edit("broken", "before-compact");
        pair.produced(&d, 0, 1, 1);
        for host in [C, X] {
            let fresh = host.paid(pair, true, 0);
            host.start(pair, "compact", PRIMER);
            let kept = host.paid(pair, true, 0);
            assert!(kept.pin == fresh.pin && kept.turn == fresh.turn);
            host.post(pair, tools::FAIL);
            host.post(pair, "");
            host.post(pair, "");
            assert!(host.paid(pair, false, 1).pin == kept.pin);
        }
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn linked_child() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        X.start(pair, "startup", &header(0, true));
        let main = X.paid(pair, true, 0);
        let start = object! {
            "session_id" => X.session,
            "hook_event_name" => "SubagentStart",
            "agent_id" => "child",
            "cwd" => pair.roots[1].name()
        };
        let starting = format!(
            "SQUEAL · registered at revision 0\nRevision 0: Squeal is still starting in this worktree and has no results yet. `squeal status --wait 60000 <path>...` waits for the files you change.\n\n{PRIMER}"
        );
        X.check(
            pair,
            0,
            "subagent-start",
            start,
            &X.context("SubagentStart", &starting),
        );
        pair.bind(&d, 1);
        pair.produced(&d, 1, 0, 0);
        let key = pair.key(1, X.session, "child");
        let child = X.state(pair, &key, true, 0);
        assert!(child.pin.generation() != main.pin.generation());
        assert_eq!(child.counts_owed, Some(true.into()));
        // Main also keeps its own root when invoked from the linked worktree.
        let compact = inputs::session_start(X.session, pair.roots[1].name(), "compact");
        X.check(
            pair,
            1,
            "session-start",
            compact,
            &X.context("SessionStart", PRIMER),
        );
        pair.roots[1].edit("broken", "linked");
        pair.produced(&d, 1, 1, 1);
        // Unlike main, the child started before its first scan and is owed counts.
        let with_counts = tools::FAIL.replace(
            "(changed helper.mjs).",
            "(changed helper.mjs): all 1 test file is current (run on the files as they are now).",
        );
        for expected in [with_counts.as_str(), "", ""] {
            let post = object! {
                "session_id" => X.session,
                "hook_event_name" => "PostToolUse",
                "cwd" => pair.roots[0].name(),
                "agent_id" => "child",
                "tool_name" => "apply_patch"
            };
            X.check(
                pair,
                0,
                "post-tool-use",
                post,
                &X.context("PostToolUse", expected),
            );
            let paid = X.state(pair, &key, false, 1);
            assert_eq!(paid.counts_owed, None);
            assert!(paid.pin == child.pin && paid.delivered.is_some());
        }
        let untouched = X.paid(pair, true, 0);
        assert!(untouched.pin == main.pin && untouched.turn == main.turn);
        assert_eq!(untouched.seen, main.seen);
        pair.shutdown(d);
    });
}
