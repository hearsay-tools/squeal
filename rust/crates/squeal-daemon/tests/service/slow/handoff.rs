use super::*;
use crate::service::hooks::drive::Step;
use std::rc::Rc;

#[test]
#[ignore = "requires paired Node executables"]
fn identical_end_cannot_rebind_an_accepted_handoff() {
    let c = live(Harness::Codex, 10000, RED);
    let stamp = hooks::now().unwrap();
    c.handoff(stamp);
    let asked = pending(c.start());
    let epoch = c.state().2;
    c.handoff(stamp);
    silent(finished(&c, asked));
    let (turn, recorded, after) = c.state();
    assert!(recorded && turn.idle.is_some());
    assert_eq!((turn.holds, after), (0, epoch));
    assert_eq!(Step::slow_calls(), (1, 1));
    c.vote(held(c.start()), true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn same_ms_end_after_projection_cannot_authorize_takehold() {
    let c = Rc::new(live(Harness::Codex, 0, RED));
    let first = pending(c.start());
    let stamp = hooks::now().unwrap();
    c.handoff(stamp);
    let epoch = c.state().2;
    let case = c.clone();
    Step::before_slow_effect(move || case.handoff(stamp));
    assert!(matches!(
        c.send(Action::Poll(first)),
        Err(Refusal::Conflict)
    ));
    let (turn, recorded, after) = c.state();
    assert!(recorded && turn.idle.is_some());
    assert_eq!((turn.holds, after), (0, epoch));
    assert_eq!(Step::slow_calls(), (1, 0));
}

#[test]
#[ignore = "requires paired Node executables"]
fn same_ms_end_after_projection_cannot_authorize_request() {
    let c = Rc::new(live(Harness::ClaudeCode, 10000, RED));
    let first = pending(c.start());
    let stamp = hooks::now().unwrap();
    c.handoff(stamp);
    let case = c.clone();
    Step::before_slow_effect(move || case.handoff(stamp));
    silent(c.send(Action::Poll(first)).unwrap());
    assert_eq!(Step::slow_calls(), (1, 0));
    assert_eq!(c.state().0.holds, 0);
}

#[test]
#[ignore = "requires paired Node executables"]
fn expired_entry_still_observes_an_in_window_handoff_racing_projection() {
    let c = Rc::new(live(Harness::Codex, 0, RED));
    let Action::Prepare(mut p) = c.hook().action else {
        unreachable!()
    };
    p.started_ms -= 3100;
    let stamp = p.started_ms + 3000;
    let case = c.clone();
    Step::before_slow_check(move |_| case.handoff(stamp));
    let token = pending(c.send(Action::Prepare(p)).unwrap());
    assert!(matches!(
        c.send(Action::Poll(token)),
        Ok(Reply::Answer {
            answer: Answer::Block(_),
            ..
        })
    ));
    assert_eq!(Step::slow_calls(), (1, 0));
    assert_eq!(c.state().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn stale_handoff_is_not_accepted_before_a_timely_one() {
    let c = live(Harness::Codex, 0, RED);
    let Action::Prepare(p) = c.hook().action else {
        unreachable!()
    };
    c.handoff(p.started_ms - 2001);
    let token = pending(c.send(Action::Prepare(p)).unwrap());
    assert_eq!(c.state().0.holds, 0);
    c.handoff(hooks::now().unwrap());
    assert!(matches!(
        c.send(Action::Poll(token)),
        Ok(Reply::Answer {
            answer: Answer::Block(_),
            ..
        })
    ));
    assert_eq!(Step::slow_calls(), (1, 0));
    assert_eq!(c.state().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn same_ms_end_during_tentative_acceptance_discards_the_proposed_request() {
    let c = Rc::new(live(Harness::Codex, 10000, RED));
    let first = pending(c.start());
    let stamp = hooks::now().unwrap();
    c.handoff(stamp);
    let case = c.clone();
    Step::before_slow_check(move |s| {
        case.handoff(stamp);
        assert_eq!(
            s.recheck().unwrap_err().to_string(),
            "main evidence changed"
        );
    });
    let retry = pending(c.send(Action::Poll(first)).unwrap());
    assert_eq!(Step::slow_calls(), (1, 0));
    let asked = pending(c.send(Action::Poll(retry)).unwrap());
    c.vote(held(finished(&c, asked)), true);
    assert_eq!(Step::slow_calls(), (1, 1));
    assert_eq!(c.state().0.holds, 1);
}
