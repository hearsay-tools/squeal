//! 032-556: a clone whose shared pool cannot be used keeps to `hostSlots`
//! and the background ceiling on its own, says why, and takes the pool up
//! again when it works.
use super::*;

const LIMITS: Limits = Limits { most: 3, budget: 2 };

/// A 16-CPU clone whose worktrees state three slots, two of them for backlog.
fn clone(n: usize) -> (Capacity, Exchange, Vec<Admission>) {
    let (capacity, mut ex) = hosted(16);
    let roots: Vec<_> = (0..n).map(|_| capacity.register().unwrap()).collect();
    for a in &roots {
        assert!(ex.limits(a.root(), LIMITS));
    }
    (capacity, ex, roots)
}

/// One planned turn. Starts what the pool grants and returns the workers.
fn plan(a: &mut Admission, now: u64, kind: Kind, want: usize) -> (usize, Decision) {
    let mut turn = a.turn(now);
    let workers = turn.offer(ask(kind, want, 1)).map_or(0, |g| g.workers);
    let running = tier(kind, Allocation::Local(workers), 1);
    (workers, turn.finish((workers > 0).then_some(&running)))
}

/// The agent says that it cannot use the pool for `a`'s only demand.
fn fail(ex: &mut Exchange, now: u64, why: &str) {
    let (root, generation, _, _) = demand(ex, now);
    ex.report(root, None, Some(why.to_owned()));
    ex.refused(now, root, generation, Answer::Failed);
}

#[test]
fn worktrees_without_the_pool_share_the_ceiling_not_the_whole_clone() {
    let (capacity, mut ex, mut w) = clone(3);
    assert_eq!(plan(&mut w[0], 0, Kind::Backlog, 9).0, 0, "no answer yet");
    fail(&mut ex, 1, "no directory");
    assert_eq!(plan(&mut w[0], 25, Kind::Backlog, 9).0, 2, "the budget");
    // The sibling finds the budget used and starts nothing.
    assert_eq!(plan(&mut w[1], 26, Kind::Backlog, 9).0, 0);
    fail(&mut ex, 27, "no directory");
    let (workers, decision) = plan(&mut w[1], 50, Kind::Backlog, 9);
    assert_eq!(workers, 0);
    let gate = decision.waits[0].gate.expect("status says what is in use");
    assert_eq!((gate.host_slots, gate.grants), (2, 2));
    // A checkpoint may use the last of the three slots, and no more.
    w[1].turn(51).finish(None);
    assert_eq!(plan(&mut w[2], 51, Kind::Slow, 9).0, 0);
    fail(&mut ex, 52, "no directory");
    assert_eq!(plan(&mut w[2], 75, Kind::Slow, 9).0, 1);
    assert_eq!(capacity.usage().local, 3);
}

#[test]
fn analysis_and_returns_keep_to_the_same_room() {
    let (_capacity, mut ex, mut w) = clone(2);
    let lint = w[1].analysis();
    let _ = plan(&mut w[0], 0, Kind::Backlog, 9);
    fail(&mut ex, 1, "no directory");
    assert_eq!(plan(&mut w[0], 25, Kind::Backlog, 9).0, 2);
    assert!(lint.try_backlog(26).is_err());
    fail(&mut ex, 27, "no directory");
    assert!(lint.try_backlog(50).is_err(), "the budget is in use");
    w[0].turn(51).finish(None);
    let permit = lint.try_backlog(52).expect("room again");
    // A remote run that comes back finds one slot of the budget.
    let run = tier(Kind::Backlog, Allocation::Remote(Some(2)), 2);
    let works = [work(0), work(1)];
    let refs: Vec<&Work> = works.iter().collect();
    let back = w[0].handoff().flight(Entitlement::of(&run, &refs));
    w[0].turn(53).finish(Some(&run));
    assert_eq!(back.back(), Back::Busy, "no answer yet");
    fail(&mut ex, 54, "no directory");
    assert_eq!(back.back(), Back::Leased(1));
    drop(permit);
}

#[test]
fn a_lost_agent_leaves_its_clone_working_inside_the_same_room() {
    let (capacity, mut ex, mut w) = clone(2);
    staged(&mut w[0], &mut ex, 0, 1, 1, 7);
    assert_eq!(plan(&mut w[0], 25, Kind::Backlog, 1).0, 1);
    assert_eq!(plan(&mut w[1], 26, Kind::Backlog, 9).0, 0, "no answer");
    drop(ex);
    capacity.host_lost("the thread ended");
    assert!(
        capacity.host_held(),
        "the running tier still has its permit"
    );
    let (workers, decision) = plan(&mut w[1], 50, Kind::Backlog, 9);
    assert_eq!(workers, 1, "what the budget leaves");
    assert_eq!(decision.trouble.as_deref(), Some("the thread ended"));
    w[0].turn(51).finish(None);
    assert!(!capacity.host_held());
    assert_eq!(plan(&mut w[0], 52, Kind::Backlog, 9).0, 1);
}

#[test]
fn a_new_agent_learns_every_worktree_and_what_runs_now() {
    let (capacity, ex, mut w) = clone(2);
    w[0].expect_backlog(5);
    drop(ex);
    capacity.host_lost("the thread ended");
    let edit = w[1].analysis().running_edit();
    let mut ex = capacity.host_again();
    // Until the new agent works, the clone stays on its own.
    assert_eq!(plan(&mut w[0], 10, Kind::Backlog, 1).0, 1);
    w[0].turn(11).finish(None);
    let notices = ex.poll(12);
    let (a, b) = (w[0].root(), w[1].root());
    assert!(notices.contains(&Notice::Quiet { root: a, files: 5 }));
    assert!(notices.contains(&Notice::Running {
        root: b,
        workers: 1
    }));
    assert!(ex.limits(a, LIMITS) && ex.limits(b, LIMITS));
    drop(edit);
    w[0].expect_backlog(0);
    // It asks the agent again, and no trouble is left to show.
    staged(&mut w[0], &mut ex, 20, 1, 1, 1);
    let (workers, decision) = plan(&mut w[0], 45, Kind::Backlog, 1);
    assert_eq!((workers, decision.trouble), (1, None));
}

#[test]
fn a_worktree_that_leaves_while_the_agent_is_lost_leaves_nothing() {
    let (capacity, ex, w) = clone(2);
    drop(ex);
    capacity.host_lost("the thread ended");
    drop(w);
    let mut ex = capacity.host_again();
    assert_eq!(ex.poll(1), vec![]);
    assert_eq!(ex.tracked(), 0);
}

#[test]
fn a_refused_ask_says_what_the_host_reads_and_an_unanswered_one_only_waits() {
    let (_capacity, mut ex, mut w) = clone(1);
    let (_, decision) = plan(&mut w[0], 0, Kind::Backlog, 1);
    assert_eq!(decision.waits.len(), 1);
    assert_eq!(decision.waits[0].gate, None, "no answer is not a refusal");
    let gate = host::Gate {
        busy_cores: Some(14.0),
        cpus: 16,
        host_slots: 15,
        grants: 7,
    };
    let (root, generation, _, _) = demand(&mut ex, 1);
    ex.report(root, Some(gate), None);
    ex.refused(1, root, generation, Answer::Busy);
    let (_, decision) = plan(&mut w[0], 25, Kind::Backlog, 1);
    assert_eq!(decision.waits[0].gate, Some(gate));
    // Another lane of the same worktree waits for the same host.
    let mut turn = w[0].turn(50);
    let other = Ask {
        lane: Lane(1),
        ..ask(Kind::Backlog, 5, 2)
    };
    assert!(turn.offer(ask(Kind::Backlog, 1, 1)).is_none());
    let _ = turn.offer(other);
    let lanes: Vec<_> = (turn.finish(None).waits.iter())
        .map(|w| (w.ask.lane, w.gate))
        .collect();
    assert_eq!(lanes, [(Lane(0), Some(gate)), (Lane(1), Some(gate))]);
}
