//! The flight ends after Slow wins and checks the handoff but before the
//! registration owner receives Groups. Keep the original poll alive.
use super::*;
use crate::registration::{AFTER_GROUPS_SENT, BEFORE_GROUPS};

#[test]
#[ignore = "requires paired Node executables"]
fn completion_before_groups_dispatch_keeps_the_request() {
    let c = Rc::new(live(Harness::Codex, 10000, GATE));
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    c.event(|ctx| {
        let h = ctx.engine().unwrap().clone();
        assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
        wait(|| h.temp().join("starts").exists());
        let case = c.clone();
        BEFORE_GROUPS.set(Some(Box::new(move || {
            assert!(h.last().unwrap().executing);
            let release = case.f.stall();
            fs::write(h.temp().join("go"), "").unwrap();
            wait(|| {
                h.last()
                    .is_ok_and(|o| o.pending && o.running && !o.executing)
            });
            AFTER_GROUPS_SENT.set(Some(Box::new(move || {
                // FIFO: Groups has reached control and the writer is still stalled.
                assert!(!h.hook_status(end()).unwrap().ready);
                release.send(()).unwrap();
            })));
        })));
    });
    let next = pending(c.send(Action::Poll(token)).unwrap());
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        let last = h.last().unwrap();
        assert!(last.ready && !last.running && !last.pending && last.notifications == 1);
        assert_eq!(fs::read(h.temp().join("starts")).unwrap(), b"x");
    });
    let report = held(c.send(Action::Poll(next)).unwrap());
    assert_eq!(Step::slow_calls(), (1, 1));
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
    c.vote(report, true);
    silent(another_stop(&c));
}
