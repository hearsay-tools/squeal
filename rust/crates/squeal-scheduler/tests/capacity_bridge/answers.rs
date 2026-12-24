//! 032-556: the owner is told of each answer, so that it does not have to look.
use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

fn told(a: &Admission) -> Arc<AtomicUsize> {
    let n = Arc::new(AtomicUsize::new(0));
    let count = n.clone();
    a.on_answer(move || _ = count.fetch_add(1, SeqCst));
    n
}

#[test]
fn each_answer_to_the_planner_is_told_once_and_a_stale_one_never() {
    let (capacity, mut ex) = hosted(2);
    let mut a = capacity.register().unwrap();
    let b = capacity.register().unwrap();
    let (root, n, other) = (a.root(), told(&a), told(&b));
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 1, 1)).unwrap().wait);
    turn.finish(None);
    let (_, generation, ..) = demand(&mut ex, 1);
    assert_eq!(n.load(SeqCst), 0, "asked, not answered");
    assert_eq!(
        ex.refused(2, root, generation, Answer::Busy),
        Reply::Installed
    );
    assert_eq!(n.load(SeqCst), 1);
    assert_eq!(ex.staged(3, root, generation, 7, 1), Reply::Installed);
    assert_eq!(n.load(SeqCst), 2);
    assert_eq!(ex.staged(3, root, generation, 8, 1), Reply::Stale);
    assert_eq!(ex.refused(3, root, 99, Answer::Busy), Reply::Stale);
    assert_eq!((n.load(SeqCst), other.load(SeqCst)), (2, 0));
    // The turn it is told to take starts at once.
    let mut turn = a.turn(3);
    assert_eq!(turn.offer(ask(Kind::Backlog, 1, 1)).unwrap().workers, 1);
    turn.finish(None);
}

#[test]
fn an_answer_to_a_lint_part_is_not_the_planners() {
    let (capacity, mut ex) = hosted(2);
    let a = capacity.register().unwrap();
    let n = told(&a);
    assert!(a.analysis().try_backlog(0).is_err());
    let (root, generation, purpose, _) = demand(&mut ex, 1);
    assert_eq!(purpose, Purpose::Analysis);
    assert_eq!(ex.staged(2, root, generation, 4, 1), Reply::Installed);
    assert_eq!(n.load(SeqCst), 0);
}

#[test]
fn the_alarm_may_use_the_pool() {
    let (capacity, mut ex) = hosted(2);
    let mut a = capacity.register().unwrap();
    let (seen, pool) = (told(&a), capacity.clone());
    let n = seen.clone();
    a.on_answer(move || _ = n.fetch_add(1 + pool.usage().local, SeqCst));
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 1, 1)).unwrap().wait);
    turn.finish(None);
    let (root, generation, ..) = demand(&mut ex, 1);
    assert_eq!(ex.staged(2, root, generation, 4, 1), Reply::Installed);
    assert_eq!(seen.load(SeqCst), 1);
}
