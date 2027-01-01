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

/// Its record of each call, which the commit says to be of no result.
#[cfg(feature = "daemon-allocator")]
fn record(case: &Case) {
    let stored = case.book.beside(deadline(), |tx| {
        let sql = "INSERT OR REPLACE INTO meta(key,value) VALUES ('a reader','1')";
        tx.execute(sql, [])
    });
    assert!(matches!(stored, Ok(1)));
}

/// Each job is a commit of its own, and says for itself what it changed. So the
/// record hides no result that a run stores just before or after it.
#[cfg(feature = "daemon-allocator")]
#[test]
fn a_result_stored_beside_the_record_of_a_subagent_is_read() {
    for (before, after) in [(0, 1), (1, 0), (1, 1)] {
        let case = Case::new();
        let guards = case.check(2, None);
        let wt = case.book.worktree().to_owned();
        let result = Job::journal(wt.clone(), Priority::Edit, move |tx, _| {
            let sql = "UPDATE main.known_states SET outcome='fail',validity='current'
                WHERE worktree_id=? AND check_id=1 AND outcome='pass'";
            assert_eq!(tx.execute(sql, [&wt])?, 1);
            let dirty = vec![TestFileRef::new("p", "x.js")];
            let inventory = None;
            Ok(((), Effect::Files { dirty, inventory }))
        });
        (0..before).for_each(|_| record(&case));
        let run = case.writers.writer(Main).submit(result).unwrap();
        (0..after).for_each(|_| record(&case));
        assert!(matches!(
            run.wait_until(deadline()),
            Completion::Committed(())
        ));
        let [a, _] = case.check(1, Some(&guards));
        assert!(!a.same_digest(&guards[0]), "the result is news");
    }
}

/// However long it works: it uses no results of another worktree, and its own
/// records end those that no hook has used for a minute.
#[cfg(feature = "daemon-allocator")]
#[test]
fn a_subagent_at_work_keeps_no_results_that_nobody_uses() {
    let case = Case::new();
    snapshot(&case.scratch, &case.a);
    record(&case);
    assert!(warm(&case));
    writer::snapshot(&case.scratch, Main, |tx| {
        writer::epoch(tx).unwrap().images.older();
        Ok(())
    })
    .unwrap();
    record(&case);
    assert!(!warm(&case));
}
