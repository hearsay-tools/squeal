//! An edit while a waiting Stop reads. The engine refuses as Busy until it has taken it in.
use super::*;
use std::cell::Cell;

/// The next check of a Stop finds an engine with an edit it cannot store yet.
/// It can after `held`. Returns when it first refused.
fn edited_during_the_check(c: &Rc<Case>, held: Duration) -> Rc<Cell<Option<Instant>>> {
    let first = Rc::new(Cell::new(None));
    let refused_at = first.clone();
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
        refused_at.set(Some(Instant::now()));
        thread::spawn(move || {
            thread::sleep(held);
            release.send(()).unwrap();
        });
    });
    first
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_during_a_poll_keeps_the_wait_and_the_hold() {
    let c = Rc::new(live(Harness::Codex, 10000, RED));
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    edited_during_the_check(&c, Duration::from_millis(100));
    let reply = answered(&c, || c.send(Action::Poll(token)).unwrap());
    c.vote(held(reply), true);
    assert_eq!(Step::slow_calls().0, 1);
    assert_eq!(c.state().0.holds, 1);
}

/// A Stop waits for its groups. An edit comes at `left` before the end of that
/// wait, or at the `past` after it, and the engine cannot take it in for long.
/// Asking again takes no more than that wait has.
fn refused_with_the_end_of_the_wait(left: Duration, past: Duration) {
    const WAIT: Duration = Duration::from_secs(2);
    let c = groups::mixed_with(WAIT.as_millis() as u32, RED);
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    let next = asked(&c, || c.send(Action::Poll(token)).unwrap());
    let ends = Instant::now() + WAIT;
    c.event(|ctx| {
        // One group has its result, the other one runs.
        let h = ctx.engine().unwrap();
        wait(|| {
            let one = h.last().is_ok_and(|o| o.notifications == 1);
            one && h.temp().join("starts").exists()
        });
    });
    thread::sleep((ends + past - left).saturating_duration_since(Instant::now()));
    let refused = edited_during_the_check(&c, Duration::from_millis(1500));
    let reply = c.send(Action::Poll(next));
    let late = refused.get().unwrap().max(ends).elapsed();
    assert!(matches!(reply, Err(Refusal::Busy | Refusal::Unavailable)));
    assert!(late < Duration::from_millis(500), "{late:?}");
    assert_eq!(c.state().0.holds, 0);
    assert_eq!(Step::slow_calls(), (1, 1));
}

#[test]
#[ignore = "requires paired Node executables"]
fn asking_again_ends_with_the_wait_for_the_groups() {
    refused_with_the_end_of_the_wait(Duration::from_millis(300), Duration::ZERO);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_wait_that_is_over_asks_no_second_time() {
    refused_with_the_end_of_the_wait(Duration::ZERO, Duration::from_millis(50));
}
