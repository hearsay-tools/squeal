//! Cancelling an unsatisfied demand: only the incarnation's latest refused
//! generation, and the pool withdraws only when no incarnation of the root
//! still waits. Leases, claims and edits are untouched.

use crate::common::*;

/// A root whose four permits are held elsewhere, so every look waits.
fn saturated(label: &str) -> (Runtime, Clock, Child) {
    let rt = Runtime::new(label);
    let holder = hold_elsewhere(&rt, &[0, 1, 2, 3]);
    (rt, Clock::new(), holder)
}

#[test]
fn the_latest_cancelled_generation_clears_the_wait_and_an_obsolete_one_does_not() {
    let (rt, clock, holder) = saturated("withdraw");
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, config("a", 4));
    for generation in 1..=100 {
        assert!(busy(&pools.acquire(inc, generation, checkpoint(2))));
    }
    assert_eq!(mark_json(&rt, "a").unwrap()["want"].as_i64(), Some(2));
    assert!(!pools.withdraw(inc, 99), "an obsolete generation");
    assert!(mark_json(&rt, "a").is_some());
    assert!(pools.withdraw(inc, 100));
    assert!(mark_json(&rt, "a").is_none(), "no 30 s residue");
    assert!(!pools.withdraw(inc, 100), "only once");
    holder.finish();
}

#[test]
fn another_incarnations_wait_keeps_the_mark_until_it_retires() {
    let (rt, clock, holder) = saturated("outstanding");
    let mut pools = driver(&clock);
    let one = register(&mut pools, &rt, config("a", 4));
    let two = register(&mut pools, &rt, config("a", 4));
    assert!(busy(&pools.acquire(one, 1, checkpoint(1))));
    clock.advance(100);
    assert!(busy(&pools.acquire(two, 1, checkpoint(2))));
    let since = mark_json(&rt, "a").unwrap()["since"].as_i64();
    assert!(pools.withdraw(one, 1));
    let mark = mark_json(&rt, "a").unwrap();
    assert_eq!(mark["since"].as_i64(), since, "two still waits");
    assert!(pools.retire(two));
    assert!(mark_json(&rt, "a").is_none());
    assert!(
        !pools.withdraw(two, 1),
        "a retired incarnation withdraws nothing"
    );
    holder.finish();
}

#[test]
fn a_held_or_claimed_lease_survives_the_cancellation_of_another_demand() {
    let rt = Runtime::new("leased");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, config("a", 4));
    let holder = hold_elsewhere(&rt, &[2, 3]);
    let (lease, grant) = staged(pools.acquire(inc, 1, checkpoint(4)));
    assert_eq!(grant, 2, "partly served: 2 of its 4");
    assert_eq!(
        pools.claim(lease, inc, 1, checkpoint(4)),
        squeal_daemon::host_pool::Claim::Claimed
    );
    assert!(busy(&pools.acquire(inc, 2, checkpoint(1))));
    assert_eq!(mark_json(&rt, "a").unwrap()["want"].as_i64(), Some(5));
    assert!(pools.withdraw(inc, 2));
    let mark = mark_json(&rt, "a").unwrap();
    assert_eq!(
        (mark["want"].as_i64(), mark["grant"].as_i64()),
        (Some(4), Some(2))
    );
    assert!(
        mark["since"].as_i64().is_some(),
        "the lease's own wait stays"
    );
    assert_eq!(pools.claimed(lease), Some(true));
    assert_eq!(busy_elsewhere(&rt, &[0, 1]), [0, 1]);
    holder.finish();
}
