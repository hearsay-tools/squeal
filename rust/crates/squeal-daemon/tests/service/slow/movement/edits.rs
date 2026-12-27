//! An edit while a waiting Stop reads. The engine refuses as Busy until it has taken it in.
use super::*;

/// The next check of a Stop finds an engine with an edit it cannot store yet.
/// It can after `held`.
fn edited_during_the_check(c: &Rc<Case>, held: Duration) {
    let mut handle = None;
    c.event(|ctx| handle = Some(ctx.engine().unwrap().clone()));
    let (h, case) = (handle.unwrap(), c.clone());
    Step::before_slow_check(move |s| {
        let release = case.f.stall();
        let file = case.f.settings.root.join("x.test.mjs");
        fs::write(file, format!("{RED}// edited")).unwrap();
        wait(|| h.last().is_ok_and(|o| !o.ready));
        let refused = s.recheck().unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::WouldBlock, "{refused}");
        std::thread::spawn(move || {
            std::thread::sleep(held);
            release.send(()).unwrap();
        });
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_during_a_poll_keeps_the_wait_and_the_hold() {
    let c = Rc::new(live(Harness::Codex, 10000, RED));
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    edited_during_the_check(&c, Duration::from_millis(100));
    let next = pending(c.send(Action::Poll(token)).unwrap());
    c.vote(held(finished(&c, next)), true);
    assert_eq!(Step::slow_calls().0, 1);
    assert_eq!(c.state().0.holds, 1);
}
