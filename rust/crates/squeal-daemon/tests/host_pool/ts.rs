//! The Rust driver and TypeScript 0.1.812's own pool in one directory: fair
//! shares split 5 and 4 of 9 by seniority each way, a TypeScript waiter
//! older than a Rust tier is left its share, no permit is held twice, and a
//! killed TypeScript daemon's permits come back at once. Needs `SQUEAL_NODE`
//! (Node 22.19 or later) and the repository's `src/` tree.

use crate::common::*;

fn ts_pool(rt: &Runtime) -> Child {
    let dir = rt.pool().to_string_lossy().into_owned();
    let mut child = Child::ts(&[&dir, "ts-wt", "9", "10"]);
    assert_eq!(child.expect("ready"), "ready");
    child
}

fn ts_acquire(ts: &mut Child, want: usize) -> usize {
    ts.say(&format!("acquire {want} 1 checkpoint"));
    let line = ts.expect("grant ");
    line["grant ".len()..].parse().unwrap()
}

fn pause() {
    std::thread::sleep(std::time::Duration::from_millis(20));
}

#[test]
#[ignore = "needs SQUEAL_NODE and the TypeScript tree"]
fn ts_rust_older_rust_waiter_takes_five_and_typescript_four() {
    let rt = Runtime::new("ts-rust-first");
    let mut pools = real_driver();
    let inc = register(&mut pools, &rt, config("rs-wt", 9));
    let all: Vec<usize> = (0..9).collect();
    let holder = hold_elsewhere(&rt, &all);
    assert!(busy(&pools.acquire(inc, 1, checkpoint(9))));
    pause();
    let mut ts = ts_pool(&rt);
    assert_eq!(ts_acquire(&mut ts, 9), 0, "everything is held");
    holder.finish();
    let (lease, grant) = staged(pools.acquire(inc, 2, checkpoint(9)));
    assert_eq!(
        (grant, pools.permits(lease)),
        (5, Some(vec![0, 1, 2, 3, 4]))
    );
    assert_eq!(ts_acquire(&mut ts, 9), 4, "TypeScript reads Rust's mark");
    assert_eq!(
        busy_elsewhere(&rt, &all),
        all,
        "no permit free or held twice"
    );
    ts.kill();
    assert_eq!(
        busy_elsewhere(&rt, &all),
        [0, 1, 2, 3, 4],
        "killed: freed at once"
    );
    assert!(pools.release(lease));
}

#[test]
#[ignore = "needs SQUEAL_NODE and the TypeScript tree"]
fn ts_an_older_typescript_waiter_is_left_its_share_by_a_younger_rust_tier() {
    let rt = Runtime::new("ts-ts-first");
    let mut pools = real_driver();
    let inc = register(&mut pools, &rt, config("rs-wt", 9));
    let all: Vec<usize> = (0..9).collect();
    let holder = hold_elsewhere(&rt, &all);
    let mut ts = ts_pool(&rt);
    assert_eq!(ts_acquire(&mut ts, 9), 0);
    pause();
    assert!(busy(&pools.acquire(inc, 1, checkpoint(9))));
    holder.finish();
    let (lease, grant) = staged(pools.acquire(inc, 2, checkpoint(9)));
    assert_eq!(
        (grant, pools.permits(lease)),
        (4, Some(vec![0, 1, 2, 3])),
        "five left free for the older TypeScript waiter"
    );
    assert_eq!(
        busy_elsewhere(&rt, &all),
        [0, 1, 2, 3],
        "the reserve went back"
    );
    assert_eq!(ts_acquire(&mut ts, 9), 5);
    assert_eq!(busy_elsewhere(&rt, &all), all);
    ts.say("release");
    assert_eq!(ts.expect("released"), "released");
    ts.finish();
    assert!(pools.release(lease));
    assert_eq!(busy_elsewhere(&rt, &all), Vec::<usize>::new());
}
