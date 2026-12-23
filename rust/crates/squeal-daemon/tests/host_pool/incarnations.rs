//! Incarnations of one root: one pool, one mark and one writer; retiring
//! one keeps the survivor's permits, wait and mark; a conflicting overlap is
//! refused without touching the live pool.

use squeal_daemon::host_pool::{Failed, Unstage};

use crate::common::*;

#[test]
fn overlapping_incarnations_share_one_mark_and_retire_separately() {
    let rt = Runtime::new("overlap");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let old = register(&mut pools, &rt, config("a", 4));
    let new = register(&mut pools, &rt, config("a", 4));
    assert_ne!(old, new);
    let (lo, _) = staged(pools.acquire(old, 1, checkpoint(2)));
    let (ln, _) = staged(pools.acquire(new, 1, checkpoint(1)));
    assert_eq!(pools.permits(lo), Some(vec![0, 1]));
    assert_eq!(pools.permits(ln), Some(vec![2]));
    let marks = std::fs::read_dir(rt.pool())
        .unwrap()
        .filter(|e| {
            let name = e.as_ref().unwrap().file_name();
            name.to_string_lossy().starts_with("pool.mark.")
        })
        .count();
    assert_eq!(marks, 1, "one mark for the root");
    assert_eq!(mark_json(&rt, "a").unwrap()["grant"].as_i64(), Some(3));

    assert!(pools.retire(old));
    assert!(!pools.retire(old), "a late retirement does nothing");
    assert_eq!(
        busy_elsewhere(&rt, &[0, 1, 2]),
        [2],
        "the survivor keeps its own"
    );
    assert!(!pools.release(lo), "the retired lease is gone");
    assert_eq!(pools.unstage(lo), Unstage::Gone);
    assert_eq!(mark_json(&rt, "a").unwrap()["grant"].as_i64(), Some(1));
    assert!(matches!(
        pools.acquire(old, 2, checkpoint(1)),
        squeal_daemon::host_pool::Acquired::Failed(Failed::Retired)
    ));

    assert!(pools.retire(new));
    assert!(
        mark_json(&rt, "a").is_none(),
        "the last one clears the mark"
    );
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2]), Vec::<usize>::new());
    // A replacement after both starts afresh.
    let again = register(&mut pools, &rt, config("a", 4));
    assert!(again != old && again != new);
}

#[test]
fn a_conflicting_overlap_is_refused_and_the_live_pool_kept() {
    let rt = Runtime::new("mismatch");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let live = register(&mut pools, &rt, config("a", 4));
    let (lease, _) = staged(pools.acquire(live, 1, checkpoint(1)));
    let got = pools.register(worktree(&rt, in_project(config("a", 4), "repo", 2)));
    let Err(Failed::Mismatch { live: kept }) = got else {
        panic!("{:?}", got.map(|_| ()))
    };
    assert_eq!(kept.project, None);
    // An invalid share normalises to the default, as the live pool's 0.75
    // did: not a conflict. A different valid share is one.
    let mut same = config("a", 4);
    same.background_share = 7.0;
    assert!(pools.register(worktree(&rt, same.clone())).is_ok());
    same.background_share = 0.5;
    assert!(matches!(
        pools.register(worktree(&rt, same)),
        Err(Failed::Mismatch { .. })
    ));
    assert_eq!(pools.permits(lease), Some(vec![0]));
}

/// The root's one mark states one wait: the latest refused look's want
/// (TS's `#pending`, one per daemon). What two overlapping incarnations
/// leave in it, measured.
#[test]
fn overlapping_waits_state_the_latest_refused_want_until_the_survivor_looks() {
    let rt = Runtime::new("overlap-wait");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let one = register(&mut pools, &rt, config("a", 4));
    let two = register(&mut pools, &rt, config("a", 4));
    let holder = hold_elsewhere(&rt, &[0, 1, 2, 3]);
    assert!(busy(&pools.acquire(one, 1, checkpoint(1))));
    let since = mark_json(&rt, "a").unwrap()["since"].as_i64();
    clock.advance(10);
    assert!(busy(&pools.acquire(two, 1, checkpoint(2))));
    let want = |rt: &Runtime| mark_json(rt, "a").map(|m| m["want"].as_i64().unwrap());
    assert_eq!(want(&rt), Some(2), "the latest look's want, not 1 + 2");
    assert!(pools.withdraw(two, 1), "two cancels; one still waits");
    assert_eq!(want(&rt), Some(2), "two's want stays until one looks");
    assert_eq!(mark_json(&rt, "a").unwrap()["since"].as_i64(), since);
    assert!(busy(&pools.acquire(one, 2, checkpoint(1))));
    assert_eq!(want(&rt), Some(1), "one's next look states its own");
    assert!(pools.retire(one));
    assert!(mark_json(&rt, "a").is_none(), "no incarnation waits");
    holder.finish();
}

/// TS parity (`#release` then `#deactivate`): the root's last lease ending
/// clears the mark although another tier of the root still waits; the
/// wait and its age stay in memory and the waiter's next look states them.
#[test]
fn releasing_the_last_lease_clears_the_mark_until_the_other_waiter_looks() {
    let rt = Runtime::new("overlap-release");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let one = register(&mut pools, &rt, config("a", 4));
    let two = register(&mut pools, &rt, config("a", 4));
    let (lease, _) = staged(pools.acquire(one, 1, checkpoint(2)));
    let holder = hold_elsewhere(&rt, &[2, 3]);
    assert!(busy(&pools.acquire(two, 1, checkpoint(1))));
    let mark = mark_json(&rt, "a").unwrap();
    assert_eq!(
        (mark["want"].as_i64(), mark["grant"].as_i64()),
        (Some(3), Some(2))
    );
    let since = mark["since"].as_i64();
    assert!(since.is_some());
    assert!(pools.release(lease));
    assert!(mark_json(&rt, "a").is_none(), "cleared, as TS clears it");
    assert_eq!(pools.mark(two), None);
    let others = hold_elsewhere(&rt, &[0, 1]);
    clock.advance(1_500);
    assert!(busy(&pools.acquire(two, 2, checkpoint(1))));
    let mark = mark_json(&rt, "a").unwrap();
    assert_eq!(
        (
            mark["want"].as_i64(),
            mark["grant"].as_i64(),
            mark["since"].as_i64()
        ),
        (Some(1), Some(0), since),
        "two's next look states its want and its first refusal's age"
    );
    others.finish();
    holder.finish();
}
