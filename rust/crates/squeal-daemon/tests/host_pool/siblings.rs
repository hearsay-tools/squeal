//! Roots of one clone in one directory: own marks are read from memory, not
//! disk, so a sibling's demand is never lost and its grant and cores count
//! once. Roots in different directories share nothing.

use squeal_daemon::host_pool::Worktree;
use squeal_scheduler::capacity::host::{Kind, TreeCpu};

use crate::common::*;

/// A tree reading that is always `cores` (one root's split of the clone's).
struct Fixed(Option<f64>);
impl TreeCpu for Fixed {
    fn read(&mut self) -> Option<f64> {
        self.0
    }
    fn reset(&mut self) {}
}

#[test]
fn a_sibling_waiter_is_served_first_and_a_shared_cap_counts_once() {
    let rt = Runtime::new("siblings");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let a = register(&mut pools, &rt, in_project(config("a", 4), "repo", 3));
    let b = register(&mut pools, &rt, in_project(config("b", 4), "repo", 3));
    let holder = hold_elsewhere(&rt, &[0, 1, 2, 3]);
    assert!(busy(&pools.acquire(b, 1, checkpoint(4))));
    holder.finish();
    clock.advance(1_000);
    // B waits, from memory: A leaves B's share of the cap free.
    let (la, ga) = staged(pools.acquire(a, 1, checkpoint(4)));
    assert_eq!((ga, pools.permits(la)), (1, Some(vec![0])));
    // A's grant is on disk and in memory; counted twice B would get 1.
    let (lb, gb) = staged(pools.acquire(b, 2, checkpoint(4)));
    assert_eq!((gb, pools.permits(lb)), (2, Some(vec![1, 2])));
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2, 3]), [0, 1, 2]);
}

#[test]
fn split_tree_cores_charge_the_clone_once() {
    let rt = Runtime::new("cores");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let root = |id: &str| Worktree {
        env: rt.env(),
        config: config(id, 7),
        tree: Some(Box::new(Fixed(Some(2.0)))),
        host: None,
    };
    let a = pools.register(root("a")).unwrap();
    let b = pools.register(root("b")).unwrap();
    assert!(pools.running(a, 3).is_some());
    assert!(pools.running(b, 3).is_some());
    clock.advance(10_000);
    assert!(pools.refresh());
    let cores = |id| match mark_json(&rt, id).unwrap()["cores"] {
        squeal_json::Value::Int(n) => n as f64,
        squeal_json::Value::Real(x) => x,
        ref other => panic!("cores {other:?}"),
    };
    assert_eq!(cores("a") + cores("b"), 4.0);
    // Ceiling 6 of 8 CPUs, the clone's 4 in use: 2, not 0 from 2 + 2 + 2.
    let (_, grant) = staged(pools.acquire(b, 1, ask(4, 1, Kind::Backlog)));
    assert_eq!(grant, 2);
}

#[test]
fn roots_in_different_runtime_directories_are_not_siblings() {
    let one = Runtime::new("dir-one");
    let two = Runtime::new("dir-two");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let a = register(&mut pools, &one, config("a", 2));
    let b = register(&mut pools, &two, config("b", 2));
    assert_ne!(pools.dir(a), pools.dir(b));
    let (la, _) = staged(pools.acquire(a, 1, checkpoint(2)));
    let (lb, _) = staged(pools.acquire(b, 1, checkpoint(2)));
    assert_eq!(pools.permits(la), Some(vec![0, 1]));
    assert_eq!(
        pools.permits(lb),
        Some(vec![0, 1]),
        "another pool's permits"
    );
    assert!(mark_json(&one, "b").is_none() && mark_json(&two, "a").is_none());
}

#[test]
fn a_sibling_that_stopped_looking_counts_only_while_its_file_is_fresh() {
    let rt = Runtime::new("stale-sibling");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let a = register(&mut pools, &rt, config("a", 4));
    let b = register(&mut pools, &rt, config("b", 4));
    let c = register(&mut pools, &rt, config("c", 4));
    let holder = hold_elsewhere(&rt, &[0, 1, 2, 3]);
    assert!(
        busy(&pools.acquire(a, 1, checkpoint(4))),
        "a waits, then stops"
    );
    holder.finish();
    clock.advance(29_999);
    // Fresh: c leaves a's older share of 2 free.
    let (lc, gc) = staged(pools.acquire(c, 1, checkpoint(4)));
    assert_eq!(gc, 2);
    assert!(pools.release(lc));
    clock.advance(1);
    // 30 s after a's last write its file would be stale: b takes all.
    let (lb, gb) = staged(pools.acquire(b, 1, checkpoint(4)));
    assert_eq!(gb, 4);
    assert!(pools.release(lb));
    // Quiet demand alone ages the same way.
    pools.expect_backlog(a, 3);
    let (lb, gb) = staged(pools.acquire(b, 2, checkpoint(4)));
    assert_eq!(gb, 2, "a's fresh quiet 3 shares the 4");
    assert!(pools.release(lb));
    clock.advance(30_000);
    let (_, gb) = staged(pools.acquire(b, 3, checkpoint(4)));
    assert_eq!(gb, 4, "a's quiet demand went stale");
}

#[test]
fn a_ticking_sibling_stays_counted_through_its_refresh() {
    let rt = Runtime::new("ticking-sibling");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let a = register(&mut pools, &rt, in_project(config("a", 4), "repo", 2));
    let b = register(&mut pools, &rt, in_project(config("b", 4), "repo", 2));
    let (_, ga) = staged(pools.acquire(a, 1, checkpoint(2)));
    assert_eq!(ga, 2);
    clock.advance(20_000);
    assert!(pools.refresh(), "a's lease ticks");
    clock.advance(15_000);
    // 35 s after a's grant, 15 s after its refresh: the cap is still full.
    assert!(busy(&pools.acquire(b, 1, checkpoint(2))));
}
