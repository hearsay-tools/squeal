// Reviewer-only test overlay; shipping product sources stay unchanged.
#[test]
#[ignore = "requires paired Node executables"]
fn reviewer_poll_keeps_its_short_absolute_deadline() {
    let c = Rc::new(live(Harness::Codex, 10000, RED));
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    edited_during_the_check(&c, Duration::from_millis(800));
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
