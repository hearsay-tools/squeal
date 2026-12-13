use super::*;
use crate::service::hooks::drive::Step;

#[test]
#[ignore = "requires paired Node executables"]
fn direct_slow_requests_once_and_a_lost_vote_leaves_news_owed() {
    let c = live(Harness::ClaudeCode, 10000, RED);
    let before = pending(direct::start(&c));
    c.handoff(hooks::now().unwrap());
    let asked = pending(c.send(Action::Poll(before)).unwrap());
    let lost = held(finished(&c, asked));
    assert_eq!(Step::slow_calls(), (1, 1));
    let (turn, recorded, epoch) = c.state();
    assert!(recorded && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
    // No verdict. The next prompt invalidates the report, not the debt.
    c.write(Write::Prompt);
    assert!(c.state().2 > epoch);
    assert!(matches!(
        c.send(Action::Verdict {
            report: lost,
            accepted: true
        }),
        Err(Refusal::Conflict)
    ));
    c.handoff(hooks::now().unwrap());
    c.vote(held(direct::start(&c)), true);
    assert_eq!(Step::slow_calls(), (2, 1));
    silent(another_stop(&c));
    silent(another_stop(&c));
}

#[test]
#[ignore = "requires paired Node executables"]
fn direct_slow_cannot_take_a_replaced_equal_ms_handoff() {
    let c = live(Harness::Codex, 10000, RED);
    let stamp = hooks::now().unwrap();
    c.handoff(stamp);
    let asked = pending(direct::start(&c));
    c.handoff(stamp);
    silent(finished(&c, asked));
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_some() && turn.holds == 0);
    assert_eq!(Step::slow_calls(), (1, 1));
}
