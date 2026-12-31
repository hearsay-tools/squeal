//! A hook that ends between its print and its vote, or that has no time left
//! for one (032-569, 032-576).
use super::*;

#[derive(Clone, Copy, Debug)]
enum Lost {
    /// The vote comes when the report's time is over.
    Late,
    Refused,
    /// No hook came between the fix and the next failure.
    Unseen,
}

impl Pair {
    /// Prints that the check passes again. That never counts as told.
    fn lose(&self, how: Lost) {
        if matches!(how, Lost::Unseen) {
            return;
        }
        let hook = after_a_tool(false);
        let over = Instant::now() + BUDGET;
        let (reply, _) = self.run(&hook, &[], |_| ());
        let reply = reply.unwrap();
        let Reply::Answer {
            report: Some(report),
            ..
        } = &reply
        else {
            panic!("no report")
        };
        let report = report.clone();
        assert!(news(reply).unwrap().contains("FAIL -> PASS"));
        if matches!(how, Lost::Refused) {
            return vote(&self.f, &self.id, &hook, report, false);
        }
        crate::poll::until(end(), 2, || Instant::now() > over + BUDGET / 10);
        let action = Action::Verdict {
            report,
            accepted: true,
        };
        assert!(call(&self.f, &self.id, Hook { action, ..hook }).is_err());
    }
}

/// The same check, skipped.
fn skip(p: &Pair) {
    let root = p.f.settings.root.clone();
    fs::write(
        root.join("x.test.mjs"),
        FAIL.replace("test('", "test.skip('"),
    )
    .unwrap();
    let registration = p.id.clone();
    let request = Request::Refresh {
        root: root.clone(),
        registration,
        files: true,
        rest: false,
    };
    p.f.service.dispatch(request, end()).unwrap();
    wait(|| {
        let request = Request::Run {
            root: root.clone(),
            registration: p.id.clone(),
            files: vec![squeal_store::repos::TestFileRef::new("app", "x.test.mjs")],
            promote_ms: 5000,
        };
        p.f.service.dispatch(request, end()).is_ok()
    });
    p.settled(&root, &p.id);
}

/// A skip hides neither the pass before it nor that there was none.
#[test]
#[ignore = "requires paired Node executables"]
fn a_skip_after_the_untold_fix_does_not_hide_the_failure() {
    let p = Pair::new();
    fixed(&p);
    p.lose(Lost::Refused);
    skip(&p);
    run(&p.f, &p.id, FAIL);
    let text = news(p.batch()).expect("never told");
    assert!(text.contains("PASS -> FAIL"), "{text}");
    p.silent();
    skip(&p);
    run(&p.f, &p.id, FAIL);
    p.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_after_a_fix_that_never_counted_as_told_is_told_once() {
    let p = Pair::new();
    fixed(&p);
    for how in [Lost::Late, Lost::Refused, Lost::Unseen] {
        p.lose(how);
        run(&p.f, &p.id, FAIL);
        let text = news(p.batch()).unwrap_or_else(|| panic!("never told: {how:?}"));
        assert!(text.contains("PASS -> FAIL"), "{text}");
        p.silent();
        // The same failure in a new run, without a pass between.
        run(&p.f, &p.id, &format!("{FAIL}//{how:?}"));
        p.settled(&p.f.settings.root, &p.id);
        p.silent();
        run(&p.f, &p.id, PASS);
    }
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    p.silent();
}

/// Its test is gone from the file.
fn gone(p: &Pair) {
    run(&p.f, &p.id, &PASS.replace("works", "another"));
}

/// The news of one hook. macOS can tell of the edit before it during the read:
/// then this hook has no news, and a later one tells it.
fn told(p: &Pair, session: &str) -> Option<String> {
    let by = end();
    loop {
        let (text, _) = super::super::busy::batch_in(&p.f, &p.id, session, false);
        if text.is_some() || !cfg!(target_os = "macos") || Instant::now() > by {
            return text;
        }
        eprintln!("no news: asked again");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Told in this session, once.
fn once_in(p: &Pair, session: &str) {
    let batch = || super::super::busy::batch_in(&p.f, &p.id, session, false).0;
    let text = told(p, session).unwrap_or_else(|| panic!("never told: {session}"));
    assert!(text.contains("failed"), "{text}");
    assert_eq!((batch(), batch()), (None, None), "{session}");
}

/// The edit takes the failing test away, and puts it back (032-962).
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_whose_test_was_gone_unseen_is_told_once() {
    let p = Pair::new();
    run(&p.f, &p.id, FAIL);
    for session in ["one", "two"] {
        once_in(&p, session);
    }
    for _ in 0..2 {
        gone(&p);
        run(&p.f, &p.id, FAIL);
        for session in ["one", "two"] {
            once_in(&p, session);
        }
    }
    // One session heard that it is gone, the other did not.
    gone(&p);
    assert!(told(&p, "one").is_some());
    run(&p.f, &p.id, FAIL);
    for session in ["one", "two"] {
        once_in(&p, session);
    }
    // Gone for good, no failure is told.
    gone(&p);
    for session in ["one", "two"] {
        for _ in 0..3 {
            let (text, _) = super::super::busy::batch_in(&p.f, &p.id, session, false);
            assert!(!text.unwrap_or_default().contains("Error: failed"));
        }
    }
}

/// A new daemon tells what came back, but not what stayed as it was, also when
/// it cannot prove the stored result and so runs the file as a new one.
#[test]
#[ignore = "requires paired Node executables"]
fn a_restart_does_not_make_a_told_failure_new() {
    let mut p = Pair::new();
    let root = p.f.settings.root.clone();
    run(&p.f, &p.id, FAIL);
    once_in(&p, "one");
    for unproved in [false, true] {
        p.f.service.unregister(&root, &p.id, end()).unwrap();
        if unproved {
            let wt = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
            p.sql(move |tx| {
                let witness = format!("dev.results.[\"{wt}\",%");
                tx.execute("DELETE FROM meta WHERE key LIKE ?", [witness])
            });
        }
        p.id = p.f.register();
        run(&p.f, &p.id, FAIL);
        p.settled(&root, &p.id);
        let (text, _) = super::super::busy::batch_in(&p.f, &p.id, "one", false);
        assert_eq!(text, None, "unproved: {unproved}");
    }
    gone(&p);
    p.f.service.unregister(&root, &p.id, end()).unwrap();
    p.id = p.f.register();
    run(&p.f, &p.id, FAIL);
    once_in(&p, "one");
}

impl Pair {
    /// Prints the news and ends right after its vote, which the daemon got in
    /// time. Another job holds the store until the hook is gone.
    fn vote_beside_a_long_write(&self) -> String {
        let hook = after_a_tool(false);
        let Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        } = call(&self.f, &self.id, hook.clone()).unwrap()
        else {
            panic!("no news")
        };
        let (go, held) = std::sync::mpsc::channel::<()>();
        let held = std::sync::Mutex::new(held);
        let job = Job::new("peer", Priority::Edit, move |_| {
            let _ = held.lock().unwrap().recv();
            Ok(())
        });
        let writer = self.f.writers.as_ref().unwrap().writer(StoreKind::Main);
        let long = writer.submit(job).unwrap();
        let action = Action::Verdict {
            report,
            accepted: true,
        };
        let request = Request::Hook {
            registration: self.id.clone(),
            root: self.f.settings.root.clone(),
            hook: Hook { action, ..hook },
        };
        let gone = Instant::now() + BUDGET / 6;
        thread::scope(|scope| {
            let vote = scope.spawn(move || self.f.service.dispatch(request, gone));
            crate::poll::until(end(), 2, || Instant::now() > gone + BUDGET / 6);
            go.send(()).unwrap();
            // Nobody reads this reply.
            let _ = vote.join().unwrap();
        });
        assert!(matches!(
            long.wait_until(end()),
            writer::Completion::Committed(())
        ));
        text.as_str().unwrap().into()
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_vote_that_waits_for_the_store_when_the_hook_ends_still_counts() {
    let p = Pair::new();
    fixed(&p);
    assert!(p.vote_beside_a_long_write().contains("FAIL -> PASS"));
    p.silent();
    run(&p.f, &p.id, FAIL);
    assert!(p.vote_beside_a_long_write().contains("PASS -> FAIL"));
    p.silent();
    // Known as told, so its fix is news.
    run(&p.f, &p.id, PASS);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    p.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_without_time_for_its_vote_leaves_the_news_to_the_next() {
    let p = Pair::new();
    fixed(&p);
    let request = Request::Hook {
        registration: p.id.clone(),
        root: p.f.settings.root.clone(),
        hook: after_a_tool(false),
    };
    let by = Instant::now() + BUDGET;
    BEFORE_CONFIRM.set(Some(Box::new(move || {
        crate::poll::until(end(), 2, || Instant::now() > by - BUDGET / 18);
    })));
    let reply = p.f.service.dispatch(request, by);
    BEFORE_CONFIRM.take();
    let reply = reply.map(|v| Reply::decode(&v).unwrap());
    assert_eq!(reply.ok().and_then(news), None);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    p.silent();
}

/// Killed between its print and its vote: rather told twice than never.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_without_any_vote_is_told_again() {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    run(&p.f, &p.id, FAIL);
    let over = Instant::now() + BUDGET;
    let (reply, _) = p.run(&after_a_tool(false), &[], |_| ());
    assert!(news(reply.unwrap()).unwrap().contains("PASS -> FAIL"));
    crate::poll::until(end(), 2, || Instant::now() > over + BUDGET / 10);
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    p.silent();
}
