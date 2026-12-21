//! One root's grants: lowest index first, the excess back at once, nothing
//! kept below the fewest, publication rolled back, stage versus claim, and
//! shrink and release closing exactly the lease's permits.

use squeal_daemon::host_pool::{Acquired, Claim, Failed, Unstage};
use squeal_presence::host::pool::{PoolMark, write_mark};
use squeal_scheduler::capacity::host::{Kind, Refusal};

use crate::common::*;

fn waiter(id: &str, want: u64, since: f64) -> PoolMark {
    PoolMark {
        id: id.into(),
        want,
        grant: 0,
        since: Some(since),
        project: None,
        slow: false,
        least: None,
        cores: None,
        background: None,
        exec: None,
    }
}

#[test]
fn an_older_waiters_reserve_is_taken_to_count_then_returned_at_once() {
    let rt = Runtime::new("reserve");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, config("a", 4));
    write_mark(
        &rt.pool(),
        &waiter("older", 2, (clock.now() - 5_000) as f64),
    )
    .unwrap();
    let (lease, grant) = staged(pools.acquire(inc, 1, checkpoint(4)));
    assert_eq!(grant, 2, "the older waiter's share of 2 is left free");
    assert_eq!(pools.permits(lease), Some(vec![0, 1]));
    assert_eq!(
        busy_elsewhere(&rt, &[0, 1, 2, 3]),
        [0, 1],
        "2 and 3 went back"
    );
    let mark = mark_json(&rt, "a").unwrap();
    assert_eq!(
        (mark["want"].as_i64(), mark["grant"].as_i64()),
        (Some(4), Some(2))
    );
}

#[test]
fn fewer_free_than_the_fewest_keeps_none() {
    let rt = Runtime::new("fewest");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, config("a", 4));
    let holder = hold_elsewhere(&rt, &[0, 1]);
    let got = pools.acquire(inc, 1, ask(4, 3, Kind::Backlog));
    let Acquired::Busy { refusal, .. } = got else {
        panic!("{got:?}")
    };
    assert_eq!(refusal, Some(Refusal::Queue));
    holder.finish();
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2, 3]), Vec::<usize>::new());
    let mark = mark_json(&rt, "a").unwrap();
    assert_eq!(mark["grant"].as_i64(), Some(0));
    assert_eq!(
        mark["least"].as_i64(),
        Some(3),
        "the wait states its fewest"
    );
    assert!(mark["since"].as_i64().is_some());
}

#[test]
fn a_failed_publication_closes_the_kept_permits_and_a_retry_is_one_lease() {
    let rt = Runtime::new("publish");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, config("a", 3));
    let mut blocker = rt.mark_path("a").into_os_string();
    blocker.push(".tmp");
    std::fs::create_dir(&blocker).unwrap();
    let got = pools.acquire(inc, 1, checkpoint(2));
    assert!(
        matches!(got, Acquired::Failed(Failed::Publish(_))),
        "{got:?}"
    );
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2]), Vec::<usize>::new());
    assert!(mark_json(&rt, "a").is_none());
    assert_eq!(pools.mark(inc), None, "the policy's mark is restored");
    std::fs::remove_dir(&blocker).unwrap();
    let (lease, grant) = staged(pools.acquire(inc, 1, checkpoint(2)));
    assert_eq!((grant, pools.permits(lease)), (2, Some(vec![0, 1])));
    let mark = mark_json(&rt, "a").unwrap();
    assert_eq!(
        (mark["grant"].as_i64(), mark["since"].is_null()),
        (Some(2), true)
    );
}

#[test]
fn an_unclaimed_stage_releases_and_a_claimed_one_stays_held() {
    let rt = Runtime::new("claim");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, config("a", 4));
    let (stage, _) = staged(pools.acquire(inc, 7, checkpoint(2)));
    assert_eq!(pools.claim(stage, inc, 6, checkpoint(2)), Claim::Stale);
    assert_eq!(pools.claim(stage, inc, 7, checkpoint(3)), Claim::Stale);
    assert_eq!(pools.claimed(stage), Some(false));
    assert_eq!(pools.unstage(stage), Unstage::Released);
    assert_eq!(busy_elsewhere(&rt, &[0, 1]), Vec::<usize>::new());
    assert_eq!(pools.claim(stage, inc, 7, checkpoint(2)), Claim::Gone);
    assert!(mark_json(&rt, "a").is_none(), "nothing held, nothing waits");

    let (lease, _) = staged(pools.acquire(inc, 8, checkpoint(2)));
    assert_ne!(lease, stage, "a lease token is never reused");
    assert_eq!(pools.claim(lease, inc, 8, checkpoint(2)), Claim::Claimed);
    assert_eq!(pools.unstage(lease), Unstage::Claimed);
    assert_eq!(
        busy_elsewhere(&rt, &[0, 1]),
        [0, 1],
        "a claim never expires"
    );
    assert!(pools.release(lease));
    assert!(!pools.release(lease), "a late release does nothing");
    assert_eq!(busy_elsewhere(&rt, &[0, 1]), Vec::<usize>::new());
}

#[test]
fn shrink_closes_the_last_taken_permits_at_once() {
    let rt = Runtime::new("shrink");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, config("a", 4));
    let (lease, grant) = staged(pools.acquire(inc, 1, checkpoint(3)));
    assert_eq!(grant, 3);
    assert_eq!(pools.shrink(lease, 1), 2);
    assert_eq!(pools.permits(lease), Some(vec![0]));
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2]), [0]);
    assert_eq!(pools.shrink(lease, 0), 0, "at least one stays");
    let mark = mark_json(&rt, "a").unwrap();
    assert_eq!(
        (mark["want"].as_i64(), mark["grant"].as_i64()),
        (Some(1), Some(1))
    );
    assert!(pools.release(lease));
    assert!(mark_json(&rt, "a").is_none());
    assert_eq!(pools.shrink(lease, 1), 0);
}
