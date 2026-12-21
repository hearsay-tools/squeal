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
