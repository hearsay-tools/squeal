use super::*;
use crate::service::hooks::drive::Step;

// A real JS producer completes between projection and the pre-effect check.
#[test]
#[ignore = "requires paired Node executables"]
fn completion_during_timeout_discards_the_open_hold_not_the_wait() {
    let source = GATE.replace("\n});", "\n throw Error('wrong');\n});");
    let c = live(Harness::Codex, 0, &source);
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    c.event(|ctx| {
        assert_eq!(ctx.handle.request_groups(&["suite"], end()).unwrap(), 1);
        let handle = ctx.handle.clone();
        wait(|| handle.temp().join("starts").exists());
        Step::before_slow_check(move || {
            fs::write(handle.temp().join("go"), "").unwrap();
            wait(|| {
                handle
                    .last()
                    .is_ok_and(|o| !o.running && !o.pending && o.notifications == 1)
            });
        });
    });
    let next = pending(c.send(Action::Poll(token.clone())).unwrap());
    assert!(matches!(
        c.send(Action::Poll(token)),
        Err(Refusal::Conflict)
    ));
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_some());
    assert_eq!(turn.holds, 0);
    let report = held(c.send(Action::Poll(next)).unwrap());
    assert_eq!(c.state().0.holds, 1);
    c.vote(report, true);
    silent(c.start());
    silent(another_stop(&c));
    c.event(|ctx| assert_eq!(fs::read(ctx.handle.temp().join("starts")).unwrap(), b"x"));
}
