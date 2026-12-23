//! 032-556: a run that started without the shared pool is stated as running
//! until its exact end, so a pool that works again does not count its room
//! as free. A leased run is never stated: its permits say it already.
use super::*;

/// What the agent is told of running workers in one poll.
fn running(ex: &mut Exchange, now: u64) -> Vec<usize> {
    (ex.poll(now).into_iter())
        .filter_map(|n| match n {
            Notice::Running { workers, .. } => Some(workers),
            _ => None,
        })
        .collect()
}

fn fail(ex: &mut Exchange, now: u64) {
    let (root, generation, _, _) = demand(ex, now);
    ex.refused(now, root, generation, Answer::Failed);
}

#[test]
fn a_test_run_without_the_pool_is_stated_until_its_ack() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait);
    turn.finish(None);
    fail(&mut ex, 1);
    let mut turn = a.turn(25);
    assert_eq!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().workers, 2);
    let run = tier(Kind::Backlog, Allocation::Local(2), 2);
    turn.finish(Some(&run));
    assert_eq!(running(&mut ex, 26), [2]);
    // A cancel or a result is not the end: only the ack is.
    a.turn(27).interrupted(Some(&run));
    assert_eq!(running(&mut ex, 28), []);
    a.turn(29).interrupted(None);
    assert!(
        ex.wait(std::time::Duration::ZERO),
        "its end wakes the agent"
    );
    assert_eq!(running(&mut ex, 30), [0]);
}

#[test]
fn a_new_agent_hears_of_the_runs_that_started_without_one() {
    let (capacity, ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    drop(ex);
    capacity.host_lost("the thread ended");
    let mut turn = a.turn(0);
    assert_eq!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().workers, 2);
    let run = tier(Kind::Backlog, Allocation::Local(2), 2);
    turn.finish(Some(&run));
    let lint = a.analysis().try_backlog(1).unwrap();
    let mut ex = capacity.host_again();
    assert_eq!(running(&mut ex, 2), [3], "the tests and the lint part");
    drop(lint);
    assert_eq!(running(&mut ex, 3), [2]);
    a.turn(4).finish(None);
    assert_eq!(running(&mut ex, 5), [0]);
}

#[test]
fn a_run_back_from_a_lost_machine_is_stated_until_it_goes_or_ends() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let run = tier(Kind::Backlog, Allocation::Remote(Some(2)), 2);
    let works = [work(0), work(1)];
    let refs: Vec<&Work> = works.iter().collect();
    let permit = a.handoff().flight(Entitlement::of(&run, &refs));
    a.turn(0).finish(Some(&run));
    assert_eq!(permit.back(), Back::Busy, "no answer yet");
    fail(&mut ex, 1);
    ex.poll(1);
    assert_eq!(permit.back(), Back::Leased(2));
    assert!(
        ex.wait(std::time::Duration::ZERO),
        "its start wakes the agent"
    );
    assert_eq!(running(&mut ex, 2), [2]);
    permit.away();
    assert_eq!(running(&mut ex, 3), [0]);
}

#[test]
fn a_leased_run_and_lint_part_are_not_stated_again() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    staged(&mut a, &mut ex, 0, 2, 2, 7);
    let mut turn = a.turn(25);
    assert_eq!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().workers, 2);
    turn.finish(Some(&tier(Kind::Backlog, Allocation::Local(2), 2)));
    let lint = a.analysis();
    lint.offer(26);
    let (root, generation, _, _) = demand(&mut ex, 27);
    assert_eq!(ex.staged(28, root, generation, 8, 1), Reply::Installed);
    let permit = lint.try_backlog(29).unwrap();
    assert_eq!(running(&mut ex, 30), []);
    drop(permit);
    a.turn(31).finish(None);
    assert_eq!(running(&mut ex, 32), []);
}
