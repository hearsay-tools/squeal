// Reviewer-only test overlay; shipping product sources stay unchanged.
#[test]
#[ignore = "requires paired Node executables"]
fn reviewer_poll_keeps_its_short_absolute_deadline() {
    let c = Rc::new(live(Harness::Codex, 10000, RED));
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    let mut handle = None;
    c.event(|ctx| handle = Some(ctx.engine().unwrap().clone()));
    let (h, case) = (handle.unwrap(), c.clone());
    Step::before_slow_check(move |s| {
        let release = case.f.stall();
        fs::write(case.f.settings.root.join("x.test.mjs"), format!("{RED}// bounded")).unwrap();
        wait(|| h.last().is_ok_and(|o| !o.ready));
        // Arm release before asking on this deliberately short caller budget.
        // recheck may itself consume that budget, so it need not be WouldBlock.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(800));
            release.send(()).unwrap();
        });
        assert!(s.recheck().is_err());
    });
    let began = std::time::Instant::now();
    let answer = c.f.service.dispatch(
        Request::Hook {
            root: c.f.settings.root.clone(),
            registration: c.id.clone(),
            hook: Hook { action: Action::Poll(token), ..c.hook() },
        },
        began + Duration::from_millis(120),
    );
    let elapsed = began.elapsed();
    eprintln!("REVIEW_BOUND elapsed_us={} reply={answer:?}", elapsed.as_micros());
    assert!(elapsed < Duration::from_millis(250), "{elapsed:?}");
    assert!(answer.is_err(), "a held, unready engine cannot confirm a report");
    std::thread::sleep(Duration::from_millis(850));
    assert_eq!(c.state().0.holds, 0);
    let next = pending(another_stop(&c));
    c.vote(held(finished(&c, next)), true);
    silent(another_stop(&c));
}
