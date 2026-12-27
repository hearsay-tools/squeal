// Reviewer-only cuts. Only test sources are overlaid on the three trees.
fn reviewer_deadline_result(c: &Rc<Case>, label: &str, action: Action) {
    let began = Instant::now();
    let by = began + Duration::from_secs(4);
    let reply = c.f.service.dispatch(
        Request::Hook {
            root: c.f.settings.root.clone(),
            registration: c.id.clone(),
            hook: Hook { action, ..c.hook() },
        },
        by,
    );
    let elapsed = began.elapsed();
    eprintln!("REVIEW_CASE label={label} call_limit_ms=4000 elapsed_us={} reply={reply:?}", elapsed.as_micros());
    let old = std::env::var("REVIEW_TAG").unwrap() == "head";
    if old && label.starts_with("not-begun") {
        assert!(reply.is_ok(), "{reply:?}");
    } else {
        assert!(matches!(reply, Err(Refusal::Busy | Refusal::Unavailable)), "{reply:?}");
    }
    if !old {
        assert!(elapsed < Duration::from_millis(500), "{elapsed:?}");
    }
    assert!(elapsed < Duration::from_millis(1800), "{elapsed:?}");
    assert_eq!(c.state().0.holds, 0);
}

#[test]
#[ignore = "requires paired Node executables"]
fn reviewer_first_busy_before_the_group_wait_begins() {
    let c = Rc::new(live(Harness::Codex, 300, RED));
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    let refused = edited_during_the_check(&c, Duration::from_millis(1400));
    reviewer_deadline_result(&c, "not-begun-policy300", Action::Poll(token));
    eprintln!("REVIEW_CASE label=not-begun-first-refusal-to-answer elapsed_us={}", refused.get().unwrap().elapsed().as_micros());
    // The test writer must be released even on the pre-retry tree.
    thread::sleep(Duration::from_millis(1500));
    let next = another_stop(&c);
    eprintln!("REVIEW_CASE later_pending={}", matches!(&next, Reply::Pending { .. }));
    let answer = match next {
        Reply::Pending { wait, .. } => finished(&c, wait),
        answer => answer,
    };
    c.vote(held(answer), true);
    eprintln!("REVIEW_CASE later_failure_accepted=1");
    silent(another_stop(&c));
}

#[test]
#[ignore = "requires paired Node executables"]
fn reviewer_first_busy_after_the_group_wait_has_expired() {
    let c = groups::mixed_with(700, RED);
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    let next = pending(c.send(Action::Poll(token)).unwrap());
    let by = Instant::now() + Duration::from_millis(700);
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        wait(|| h.last().is_ok_and(|o| o.notifications == 1) && h.temp().join("starts").exists());
    });
    thread::sleep((by + Duration::from_millis(100)).saturating_duration_since(Instant::now()));
    let refused = edited_during_the_check(&c, Duration::from_millis(1400));
    reviewer_deadline_result(&c, "already-over-policy700", Action::Poll(next));
    eprintln!("REVIEW_CASE label=already-over-first-refusal-to-answer elapsed_us={}", refused.get().unwrap().elapsed().as_micros());
    thread::sleep(Duration::from_millis(1500));
    c.event(|ctx| fs::write(ctx.engine().unwrap().temp().join("go"), "").unwrap());
    let next = another_stop(&c);
    eprintln!("REVIEW_CASE later_pending={}", matches!(&next, Reply::Pending { .. }));
    let answer = match next {
        Reply::Pending { wait, .. } => finished(&c, wait),
        answer => answer,
    };
    c.vote(held(answer), true);
    eprintln!("REVIEW_CASE later_failure_accepted=1");
    silent(another_stop(&c));
}
