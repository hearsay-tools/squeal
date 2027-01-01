//! 032-1361: who asks the shared pool for a place, and in which lane. An edit's
//! check needs none, and a check of low priority asks behind everybody else.
use squeal_scheduler::capacity::host::Lane as Pool;
use squeal_scheduler::*;

const EDIT: Moment = Moment::Edit { quiet_ms: 0 };

fn work(group: u32, path: u32) -> Work {
    Work {
        duration_ms: Some(1_000),
        group: Some(group),
        ..Work::new(FileId { project: 0, path }, format!("{path}"), 1, Lane(0))
    }
}
fn scheduler(groups: &[(u32, bool, bool)]) -> Scheduler {
    let mut s = Scheduler::new(Policy::new(4, 50, None));
    for &(id, ungated, low) in groups {
        let group = Group {
            ungated,
            low,
            after_fast: false,
            ..Group::slow(EDIT, 2)
        };
        s.configure_group(id, group);
    }
    s
}
/// A step with a pool that has no place. What was asked for is in `asks`.
fn refused(s: &mut Scheduler, now: u64, asks: &mut Vec<Ask>) -> Step {
    s.step(now, |ask| {
        asks.push(ask);
        None
    })
}

#[test]
fn an_edits_check_starts_without_a_place_in_the_pool() {
    let mut s = scheduler(&[(1, true, false)]);
    s.enqueue(0, work(1, 1), Origin::Backlog);
    s.enqueue(0, work(1, 2), Origin::Edit);
    let mut asks = vec![];
    let Step::Start(run) = refused(&mut s, 0, &mut asks) else {
        panic!("no run")
    };
    // The file that no edit changed is not taken along.
    let edited = FileId {
        project: 0,
        path: 2,
    };
    assert_eq!(run.files, [edited]);
    assert_eq!(run.allocation, Allocation::Unleased);
    assert!(!run.pool.explicit && asks.is_empty());
    // It is the background's, and waits for a place.
    s.finish(run.id, End::Completed, [(edited, Report::Accepted)]);
    assert!(matches!(refused(&mut s, 1, &mut asks), Step::Idle(_)));
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].pool.lane, Pool::Fast);
}

#[test]
fn two_checks_of_one_edit_run_at_once() {
    let mut s = scheduler(&[(1, true, false), (2, true, false)]);
    for group in [1, 2] {
        s.enqueue(0, work(group, group), Origin::Edit);
    }
    for _ in 0..2 {
        let step = refused(&mut s, 0, &mut vec![]);
        assert!(matches!(step, Step::Start(_)), "{step:?}");
    }
}

#[test]
fn a_gated_check_asks_for_an_edit_too() {
    let mut s = scheduler(&[(1, false, false)]);
    s.enqueue(0, work(1, 1), Origin::Edit);
    let mut asks = vec![];
    assert!(matches!(refused(&mut s, 0, &mut asks), Step::Idle(_)));
    assert_eq!(asks[0].pool.lane, Pool::Fast);
}

#[test]
fn a_low_check_asks_behind_the_others_and_gets_its_place() {
    let mut s = scheduler(&[(1, false, true)]);
    s.enqueue(0, work(1, 1), Origin::Edit);
    let mut asks = vec![];
    assert!(matches!(refused(&mut s, 0, &mut asks), Step::Idle(_)));
    assert_eq!(asks[0].pool.lane, Pool::Slow);
    let Step::Start(run) = s.step(100, |ask| Some(Grant::local(ask.want))) else {
        panic!("no run")
    };
    assert_eq!(run.allocation, Allocation::Local(1));
}

/// Somebody asked for the first one, and it has this machine for itself.
#[test]
fn an_edits_check_is_no_asked_one() {
    let mut s = scheduler(&[(1, true, false), (2, false, false)]);
    s.enqueue(0, work(1, 1), Origin::Edit);
    s.enqueue(0, work(2, 2), Origin::Backlog);
    let Step::Start(_) = refused(&mut s, 0, &mut vec![]) else {
        panic!("no run")
    };
    let Step::Start(run) = s.step(0, |ask| Some(Grant::local(ask.want))) else {
        panic!("the other check waits for the edit's")
    };
    assert_eq!(run.allocation, Allocation::Local(1));
}
