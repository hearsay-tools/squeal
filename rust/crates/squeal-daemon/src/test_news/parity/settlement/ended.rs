//! How long the decoded results stay (032-706).
use super::*;
use crate::writer::Effect;

fn warm(case: &Case) -> bool {
    writer::snapshot(&case.scratch, Main, |tx| {
        Ok(writer::epoch(tx).unwrap().warm())
    })
    .unwrap()
}

/// As another hook, or a run, writes.
fn commit(case: &Case, effect: fn() -> Effect) {
    let job = Job::journal(case.book.worktree(), Priority::Edit, move |_, _| {
        Ok(((), effect()))
    });
    let done = (case.writers.writer(Main).submit(job).unwrap()).wait_until(deadline());
    assert!(matches!(done, Completion::Committed(())), "{done:?}");
}

fn end() -> Action {
    Action::End {
        idle: Default::default(),
        at_revision: None,
    }
}

#[test]
fn the_last_turn_that_used_the_results_lets_go_of_them() {
    let mut case = Case::new();
    for action in [
        Action::RecordWait,
        Action::CountHold { holds: 0 },
        Action::Leaving(Some(4)),
        Action::Resume,
    ] {
        case.action(action);
        assert!(warm(&case), "its turn goes on");
    }
    case.action(end());
    assert!(!warm(&case));
    // It goes on after all, beside another session.
    let guards = case.check(2, None);
    case.action(end());
    assert!(warm(&case), "`b` is in its turn");
    commit(&case, || Effect::TurnEnded("b".into()));
    assert!(!warm(&case));
    case.check(2, Some(&guards));
}

/// Its agent was ended, or says nothing at the end of a turn.
#[test]
fn a_turn_that_never_ends_gives_the_results_back_after_a_minute() {
    let case = Case::new();
    snapshot(&case.scratch, &case.a);
    commit(&case, Effect::no_result);
    assert!(warm(&case));
    writer::snapshot(&case.scratch, Main, |tx| {
        writer::epoch(tx).unwrap().images.older();
        Ok(())
    })
    .unwrap();
    commit(&case, Effect::no_result);
    assert!(!warm(&case));
}
