//! Remote returns through the bridge (H6, 361 disposition): original kind
//! on the fast lane, fallback before settlement, cancel, exemptions.
use super::*;
use squeal_scheduler::capacity::{Back, Entitlement};

fn works(n: u32) -> Vec<Work> {
    (0..n).map(work).collect()
}

#[test]
fn a_remote_return_asks_its_original_kind_on_the_fast_lane_and_holds_until_ack() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    let w = works(3);
    let mut remote = tier(Kind::Slow, Allocation::Remote(None), 3);
    remote.pool.lane = host::Lane::Slow; // a low group's direct tier
    // Fallback before the dispatching turn settles.
    let permit = a
        .handoff()
        .flight(Entitlement::of(&remote, &w.iter().collect::<Vec<_>>()));
    assert_eq!(permit.back(), Back::Busy, "no answer yet is a wait");
    let (_, generation, purpose, asked) = demand(&mut ex, 1);
    assert!(matches!(purpose, Purpose::Return(_)));
    assert_eq!(
        (asked.kind, asked.lane),
        (host::Kind::Checkpoint, host::Lane::Fast)
    );
    assert_eq!(permit.back(), Back::Busy);
    assert_eq!(
        ex.staged(2, root, generation, 31, asked.want),
        Reply::Installed
    );
    assert_eq!(permit.back(), Back::Leased(asked.want));
    a.turn(3).finish(Some(&remote));
    assert_eq!(
        ex.poll(4),
        vec![Notice::Claimed {
            root,
            generation,
            token: 31
        }]
    );
    assert_eq!(
        permit.back(),
        Back::Leased(asked.want),
        "repeated back keeps the lease"
    );
    // Away gives it back at once; a second away is idempotent.
    permit.away();
    permit.away();
    assert_eq!(ex.poll(5), vec![Notice::Release { root, token: 31 }]);
    // Back again waits for a fresh stage of what it gave back.
    assert_eq!(permit.back(), Back::Busy);
    let (_, again, _, asked2) = demand(&mut ex, 6);
    assert!(again > generation);
    assert_eq!(asked2.want, asked.want);
    assert_eq!(ex.staged(7, root, again, 32, asked2.want), Reply::Installed);
    assert_eq!(permit.back(), Back::Leased(asked2.want));
    // Cancel before the local run starts returns what back took.
    permit.cancel();
    let notices = ex.poll(8);
    assert!(
        notices.contains(&Notice::Release { root, token: 32 }),
        "{notices:?}"
    );
    // Ack retires the flight; a late reply for its wait is stale.
    a.turn(9).interrupted(None);
    assert_eq!(ex.staged(10, root, again, 33, 1), Reply::Stale);
}

#[test]
fn a_direct_lease_and_an_unleased_start_never_wait_for_the_host() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let w = works(2);
    let refs: Vec<&Work> = w.iter().collect();
    let edit = tier(Kind::Edit, Allocation::Unleased, 2);
    a.turn(0).finish(Some(&edit));
    let permit = a.handoff().flight(Entitlement::of(&edit, &refs));
    permit.away();
    assert_eq!(permit.back(), Back::Unleased(2));
    // An explicit group request routed away comes back exempt too.
    let mut explicit = tier(Kind::Slow, Allocation::Remote(None), 2);
    explicit.pool.explicit = true;
    a.turn(1).finish(Some(&explicit));
    let permit = a.handoff().flight(Entitlement::of(&explicit, &refs));
    assert!(!permit.entitlement().leased());
    assert_eq!(permit.back(), Back::Unleased(2));
    let notices = ex.poll(2);
    assert!(
        notices.iter().all(|n| !matches!(n, Notice::Demand { .. })),
        "{notices:?}"
    );
}

#[test]
fn without_limits_a_clone_cap_below_a_returns_minimum_is_unsatisfiable_and_queue_free() {
    // With registered limits it takes the cap (`floor.rs`, decision 19219).
    let (capacity, mut ex) = hosted(1);
    let mut a = capacity.register().unwrap();
    let w: Vec<Work> = (0..2)
        .map(|p| Work {
            min_workers: 2,
            ..work(p)
        })
        .collect();
    let remote = tier(Kind::Backlog, Allocation::Remote(None), 2);
    a.turn(0).finish(Some(&remote));
    let permit = a
        .handoff()
        .flight(Entitlement::of(&remote, &w.iter().collect::<Vec<_>>()));
    assert_eq!(permit.back(), Back::Unsatisfiable);
    assert!(
        ex.poll(1)
            .iter()
            .all(|n| !matches!(n, Notice::Demand { .. }))
    );
    // A planner behind it is not blocked by a queue entry.
    let mut b = capacity.register().unwrap();
    let mut turn = b.turn(2);
    assert!(turn.offer(ask(Kind::Backlog, 1, 1)).unwrap().wait);
    turn.finish(None);
    let (root, _, _, _) = demand(&mut ex, 3);
    assert_eq!(root, b.root());
}
