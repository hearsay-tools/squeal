//! 032-545: a hook that gives up on a held store still fences every worktree.
use super::*;
use std::sync::mpsc;

/// A session that ends in two worktrees behind a held store: each worktree
/// keeps its fence, so neither tells again what the session already accepted.
#[test]
#[ignore = "requires paired Node executables"]
fn a_session_end_that_misses_its_deadline_fences_every_worktree() {
    let (f, id) = live::live();
    let s = &f.service;
    let (peer, peer_id) = stop_expiry::sibling(&f);
    let mut generation = None;
    for (settings, id) in [(&peer, &peer_id), (&f.settings, &id)] {
        let hook = Hook {
            harness: Harness::ClaudeCode,
            session: "s".into(),
            agent: "main".into(),
            action: Lifecycle::Open {
                process: None,
                origin: Origin::InTurn { primed: false },
            },
        };
        let value = s
            .dispatch(checked_request(s, settings, hook), end())
            .unwrap();
        let g = match squeal_hooks::LifecycleReply::decode(&value).unwrap() {
            squeal_hooks::LifecycleReply::Opened(g) => g,
            _ => panic!("not opened"),
        };
        generation = Some(g.clone());
        let engine = s.registry.lock().unwrap().active(&settings.root, id, end());
        restored(s, &engine.unwrap(), g);
    }
    assert!(peer.root < f.settings.root, "the peer is drained first");
    let batch = || {
        event(
            Harness::ClaudeCode,
            "main",
            generation.clone(),
            Event::PostToolBatch { edited: false },
        )
    };
    let tell = |hook: &Hook| match call(&f, &id, hook.clone()) {
        Ok(Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        }) => Some((report, text.as_str().unwrap().to_owned())),
        _ => None,
    };
    // The start message is told and paid.
    let source = Some("resume".into());
    let start = Event::Start { source };
    let hook = event(Harness::ClaudeCode, "main", generation.clone(), start);
    let (report, _) = tell(&hook).expect("the start message");
    vote(&f, &id, &hook, report, true);
    live::run(&f, &id, live::FAIL);
    let hook = batch();
    let mut failure = None;
    wait(|| {
        failure = tell(&hook);
        failure.is_some()
    });
    let (report, text) = failure.unwrap();
    assert!(text.contains("PASS -> FAIL"), "{text}");

    let (entered, begun) = mpsc::channel();
    let (release, held) = mpsc::channel::<()>();
    let other = Job::new("other", Priority::Edit, move |_| {
        entered.send(()).unwrap();
        held.recv_timeout(Duration::from_secs(5)).unwrap();
        Ok(())
    });
    drop(s.writers[0].submit(other).unwrap());
    begun.recv().unwrap();
    thread::scope(|scope| {
        let accepted = Hook {
            action: Action::Verdict {
                report,
                accepted: true,
            },
            ..hook.clone()
        };
        let paid = scope.spawn(|| call(&f, &id, accepted));
        wait(|| s.writers[0].stats().depth > 0);
        let ended = Request::HookLifecycle {
            root: peer.root.clone(),
            hook: Hook {
                harness: Harness::ClaudeCode,
                session: "s".into(),
                agent: "main".into(),
                action: Lifecycle::EndSession { generation: None },
            },
        };
        let by = Instant::now() + Duration::from_millis(100);
        assert_eq!(s.dispatch(ended, by), Err(Refusal::Unavailable));
        assert!(!s.registry.lock().unwrap().failed);
        // The accepted report is not committed yet. Nothing may be told.
        let again = tell(&batch());
        release.send(()).unwrap();
        let _ = paid.join().unwrap();
        let again = again.map(|(_, text)| text);
        assert_eq!(again, None);
    });
    // Once it is committed the worktree admits hooks again and owes nothing.
    let mut reply = None;
    wait(|| {
        reply = call(&f, &id, batch()).ok();
        reply.is_some()
    });
    assert!(matches!(reply, Some(Reply::Answer { report: None, .. })));
}
