//! 032-556: a run starts while a waiting Stop compares a quiet engine.
use super::*;

#[test]
#[ignore = "requires paired Node executables"]
fn a_run_that_starts_during_a_poll_keeps_the_wait() {
    let c = live(Harness::Codex, 10000, GATE);
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    let mut handle = None;
    c.event(|ctx| handle = Some(ctx.engine().unwrap().clone()));
    let handle = handle.unwrap();
    let h = handle.clone();
    Step::before_slow_check(move |s| {
        // The engine was quiet between two runs. The next one starts now.
        assert!(s.facts.as_ref().unwrap().fresh);
        assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
        wait(|| h.last().is_ok_and(|o| o.running) && h.temp().join("starts").exists());
        assert_eq!(s.recheck().unwrap_err().to_string(), "engine changed");
    });
    let next = rotated(&c, token);
    fs::write(handle.temp().join("go"), "").unwrap();
    c.vote(held(finished(&c, next)), true);
    // It joined the run that was going and asked for none of its own.
    assert_eq!(fs::read(handle.temp().join("starts")).unwrap(), b"x");
    assert_eq!(c.state().0.holds, 1);
}
