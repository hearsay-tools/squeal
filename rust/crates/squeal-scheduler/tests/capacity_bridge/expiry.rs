//! Follow-up review of 365: one clock decides expiry on every path, and
//! the agent hears of every root it registered exactly once at the end.
use super::*;
use squeal_scheduler::capacity::{Back, Entitlement};

#[test]
fn an_identical_offer_after_its_interest_lapsed_is_a_fresh_generation() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait);
    turn.finish(None);
    let (_, old, _, _) = demand(&mut ex, 1);
    // No agent call between 1 and 250: the same real offer must not revive it.
    let mut turn = a.turn(250);
    assert!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait);
    turn.finish(None);
    assert_eq!(ex.staged(251, root, old, 3, 2), Reply::Stale);
    assert_eq!(ex.refused(251, root, old, Answer::Busy), Reply::Stale);
    let notices = ex.poll(252);
    let Notice::Demand {
        generation: new, ..
    } = notices[1]
    else {
        panic!("{notices:?}")
    };
    assert_eq!(
        notices[0],
        Notice::Withdrawn {
            root,
            generation: old
        }
    );
    assert!(new > old);
    assert_eq!(ex.stats().generations, 2);
}

#[test]
fn another_owners_clock_ends_a_stalled_stage_before_its_owner_offers_again() {
    let (capacity, mut ex) = hosted(4);
    let (mut a, mut b) = (capacity.register().unwrap(), capacity.register().unwrap());
    let root = a.root();
    let old = staged(&mut a, &mut ex, 0, 2, 2, 8);
    // B steps at 400; A's own clock still reads 100 when it offers again.
    b.turn(400).finish(None);
    let mut turn = a.turn(100);
    assert!(
        turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait,
        "the old stage is gone"
    );
    turn.finish(None);
    let notices = ex.poll(401);
    assert_eq!(notices[0], Notice::Release { root, token: 8 });
    let Notice::Demand {
        generation: new, ..
    } = notices[1]
    else {
        panic!("{notices:?}")
    };
    assert!(new > old);
    assert_eq!(ex.staged(402, root, old, 9, 2), Reply::Stale);
}

#[test]
fn lint_and_return_demands_lapse_on_the_same_clock() {
    let (capacity, mut ex) = hosted(4);
    let (mut a, mut b) = (capacity.register().unwrap(), capacity.register().unwrap());
    let root = a.root();
    let lint = a.analysis();
    assert!(lint.try_backlog(0).is_err());
    let (_, old, purpose, _) = demand(&mut ex, 1);
    assert_eq!(purpose, Purpose::Analysis);
    assert_eq!(ex.staged(2, root, old, 20, 1), Reply::Installed);
    b.turn(300).finish(None);
    assert!(
        lint.try_backlog(10).is_err(),
        "a lapsed stage is not claimed"
    );
    let notices = ex.poll(301);
    assert_eq!(notices[0], Notice::Release { root, token: 20 });
    assert!(matches!(notices[1], Notice::Demand { generation, .. } if generation > old));
    // A return: its wait ages on the clone clock too.
    let remote = tier(Kind::Backlog, Allocation::Remote(None), 2);
    a.turn(302).finish(Some(&remote));
    let w: Vec<Work> = (0..2).map(work).collect();
    let permit = a
        .handoff()
        .flight(Entitlement::of(&remote, &w.iter().collect::<Vec<_>>()));
    assert_eq!(permit.back(), Back::Busy);
    let (_, back_old, _, _) = demand(&mut ex, 303);
    b.turn(700).finish(None);
    assert_eq!(permit.back(), Back::Busy);
    let notices = ex.poll(701);
    assert!(
        notices.contains(&Notice::Withdrawn {
            root,
            generation: back_old
        }),
        "{notices:?}"
    );
    assert_eq!(ex.staged(702, root, back_old, 21, 2), Reply::Stale);
}

#[test]
fn a_root_the_agent_registered_is_retired_exactly_once() {
    let (capacity, mut ex) = hosted(4);
    let a = capacity.register().unwrap();
    let root = a.root();
    assert!(ex.limits(root, Limits { most: 4, budget: 3 }));
    drop(a);
    assert_eq!(ex.poll(1), vec![Notice::Retired { root }]);
    assert_eq!(ex.poll(2), vec![]);
    assert_eq!(ex.tracked(), 0);
    // Dropped before the agent registered it: limits says so, and the
    // caller retires its own incarnation; nothing is kept.
    let b = capacity.register().unwrap();
    let late = b.root();
    drop(b);
    assert!(!ex.limits(late, Limits { most: 4, budget: 3 }));
    assert_eq!(ex.poll(3), vec![]);
    assert_eq!(ex.tracked(), 0);
    // Unobserved churn leaves nothing; registered churn keeps one
    // tombstone per root the agent registered, cleared by the next poll.
    for _ in 0..1_000 {
        drop(capacity.register().unwrap());
    }
    assert_eq!(ex.tracked(), 0);
    for _ in 0..3 {
        let c = capacity.register().unwrap();
        assert!(ex.limits(c.root(), Limits { most: 4, budget: 3 }));
    }
    assert_eq!(ex.tracked(), 3);
    assert_eq!(ex.poll(4).len(), 3);
    assert_eq!(ex.tracked(), 0);
}

#[test]
fn an_analysis_lease_outlives_its_admission_until_the_permit_drops() {
    let (capacity, mut ex) = hosted(4);
    let a = capacity.register().unwrap();
    let root = a.root();
    assert!(ex.limits(root, Limits { most: 4, budget: 3 }));
    let lint = a.analysis();
    assert!(lint.try_backlog(0).is_err());
    let (_, generation, _, _) = demand(&mut ex, 1);
    assert_eq!(ex.staged(2, root, generation, 50, 1), Reply::Installed);
    let permit = lint.try_backlog(3).unwrap();
    ex.poll(4);
    // The registration drops while its lint part still runs: the host
    // permit stays held and the root is not retired yet.
    drop(a);
    assert_eq!(ex.poll(5), vec![]);
    assert!(
        lint.try_backlog(6).is_err(),
        "a retired root asks for nothing"
    );
    assert_eq!(ex.poll(7), vec![]);
    drop(permit);
    assert_eq!(
        ex.poll(8),
        vec![
            Notice::Release { root, token: 50 },
            Notice::Retired { root }
        ]
    );
    assert_eq!(ex.tracked(), 0);
    assert_eq!(capacity.usage(), Default::default());
}

#[test]
fn the_next_expiry_names_when_a_demand_lapses_without_an_owner_call() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    assert_eq!(ex.next_expiry(), None);
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait);
    turn.finish(None);
    let (_, generation, _, _) = demand(&mut ex, 1);
    assert_eq!(ex.next_expiry(), Some(250));
    assert_eq!(
        ex.refused(2, root, generation, Answer::Busy),
        Reply::Installed
    );
    // A refused offer renews it and wakes nobody.
    let mut turn = a.turn(100);
    assert!(turn.offer(ask(Kind::Backlog, 2, 1)).is_none());
    turn.finish(None);
    assert!(!ex.wait(std::time::Duration::ZERO));
    assert_eq!(ex.next_expiry(), Some(350));
    assert_eq!(ex.poll(349), vec![]);
    assert_eq!(ex.poll(350), vec![Notice::Withdrawn { root, generation }]);
    assert_eq!(ex.next_expiry(), None);
    // An unclaimed stage lapses with its demand; a claim is no demand.
    staged(&mut a, &mut ex, 1_000, 2, 2, 5);
    assert_eq!(ex.next_expiry(), Some(1_250));
    assert_eq!(ex.poll(1_250), vec![Notice::Release { root, token: 5 }]);
    staged(&mut a, &mut ex, 2_000, 2, 2, 6);
    let mut turn = a.turn(2_010);
    assert_eq!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().workers, 2);
    assert_eq!(ex.next_expiry(), None);
    turn.finish(None);
}
