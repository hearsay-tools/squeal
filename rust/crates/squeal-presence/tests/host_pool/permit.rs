//! Taking permits: exact holder rows, busy is not failure, lowest index first, a failure closes
//! what the call took, links are errors, and a killed holder's permit is free at once.

use std::fs;
use std::os::unix::fs::symlink;

use squeal_json::object;
use squeal_presence::host::pool::{PoolError, permit_file, take_permit};
use squeal_presence::host::read_record;

use crate::common::{TempDir, busy_elsewhere, hold_elsewhere, holder_rows, owner, wall_ms};

#[test]
fn a_permit_records_its_exact_holder_and_stays_held() {
    let base = TempDir::new("permit-holder");
    let pool = base.pool();
    let permit = pool
        .take(0, &owner("wt-a"), &|| 1_700_000_000_123)
        .unwrap()
        .expect("free");
    assert_eq!(permit.index(), 0);
    assert_eq!(permit.path(), pool.path().join("pool.0.lock"));
    assert_eq!(
        read_record(permit.path()),
        object! {
            "kind" => "holder",
            "pid" => i64::from(std::process::id()),
            "worktreeId" => "wt-a",
            "since" => 1_700_000_000_123_i64,
        }
    );
    // Conflicting ownership in this process: busy, not an error, and the lock is kept.
    assert!(pool.take(0, &owner("wt-b"), &wall_ms).unwrap().is_none());
    assert!(busy_elsewhere(permit.path()));
    permit.release();
    assert!(!busy_elsewhere(&pool.path().join("pool.0.lock")));
    // The next holder replaces the row.
    let next = pool.take(0, &owner("wt-b"), &|| 7).unwrap().unwrap();
    assert_eq!(read_record(next.path())["worktreeId"], "wt-b");
    assert_eq!(read_record(next.path())["since"], 7);
    assert_eq!(holder_rows(next.path()), 1);
}

#[test]
fn the_clock_is_read_once_per_permit_after_its_lock() {
    let base = TempDir::new("permit-clock");
    let pool = base.pool();
    let blocker = hold_elsewhere(&pool.path().join(permit_file(0)), "other");
    let reads = std::cell::Cell::new(0);
    let clock = || {
        reads.set(reads.get() + 1);
        100 + reads.get()
    };
    let held = pool.take_up_to(3, 2, &owner("wt"), &clock).unwrap();
    assert_eq!(reads.get(), 2, "a busy permit reads no clock");
    assert_eq!(read_record(held[0].path())["since"], 101);
    assert_eq!(read_record(held[1].path())["since"], 102);
    blocker.finish();
}

#[test]
fn take_up_to_takes_the_lowest_free_permits_up_to_count() {
    let base = TempDir::new("permit-order");
    let pool = base.pool();
    let blocker = hold_elsewhere(&pool.path().join(permit_file(1)), "other");
    let held = pool.take_up_to(5, 3, &owner("wt"), &wall_ms).unwrap();
    let indexes: Vec<usize> = held.iter().map(|p| p.index()).collect();
    assert_eq!(indexes, [0, 2, 3]);
    assert!(!pool.path().join(permit_file(4)).exists(), "never tried");
    // The caller closes what the policy does not keep: dropping a permit returns it.
    let mut held = held;
    drop(held.pop());
    assert!(!busy_elsewhere(&pool.path().join(permit_file(3))));
    assert!(busy_elsewhere(&pool.path().join(permit_file(2))));
    drop(held);

    assert!(
        pool.take_up_to(5, 0, &owner("wt"), &wall_ms)
            .unwrap()
            .is_empty()
    );
    let few = pool.take_up_to(2, 5, &owner("wt"), &wall_ms).unwrap();
    assert_eq!(few.iter().map(|p| p.index()).collect::<Vec<_>>(), [0]);
    assert!(
        !pool.path().join(permit_file(4)).exists(),
        "slots bound the tries"
    );
    drop(few);
    blocker.finish();
}

#[test]
fn a_failure_closes_the_permits_that_call_took_and_no_others() {
    let base = TempDir::new("permit-failure");
    let pool = base.pool();
    let earlier = pool.take(2, &owner("wt"), &wall_ms).unwrap().unwrap();
    let bad = pool.path().join(permit_file(1));
    fs::write(&bad, "not a database, ".repeat(64)).unwrap();
    match pool.take_up_to(4, 4, &owner("wt"), &wall_ms) {
        Err(PoolError::Sqlite { path, .. }) => assert_eq!(path, bad),
        other => panic!("expected the bad permit's error, got {other:?}"),
    }
    assert!(!busy_elsewhere(&pool.path().join(permit_file(0))), "closed");
    assert!(
        busy_elsewhere(earlier.path()),
        "an earlier call's permit is kept"
    );
}

#[test]
fn links_and_directories_in_a_permits_place_are_errors() {
    let base = TempDir::new("permit-links");
    let pool = base.pool();
    let outside = base.0.join("outside.db");
    symlink(&outside, pool.path().join(permit_file(0))).unwrap();
    assert!(matches!(
        pool.take(0, &owner("wt"), &wall_ms),
        Err(PoolError::Sqlite { .. })
    ));
    assert!(!outside.exists(), "a dangling link's target is not created");
    fs::write(&outside, "x").unwrap();
    assert!(pool.take(0, &owner("wt"), &wall_ms).is_err());
    assert_eq!(fs::read(&outside).unwrap(), b"x");

    fs::create_dir(pool.path().join(permit_file(1))).unwrap();
    assert!(pool.take(1, &owner("wt"), &wall_ms).is_err());
}

#[test]
fn a_hard_link_to_a_held_permit_is_the_same_permit() {
    let base = TempDir::new("permit-hardlink");
    let pool = base.pool();
    let held = pool.take(0, &owner("wt"), &wall_ms).unwrap().unwrap();
    fs::hard_link(held.path(), pool.path().join(permit_file(1))).unwrap();
    // SQLite finds the same inode locked in this process: busy, and its close keeps the lock.
    assert!(pool.take(1, &owner("wt"), &wall_ms).unwrap().is_none());
    assert!(busy_elsewhere(held.path()));
    assert!(busy_elsewhere(&pool.path().join(permit_file(1))));
}

#[test]
fn a_killed_holders_permit_is_free_at_once() {
    let base = TempDir::new("permit-kill");
    let pool = base.pool();
    let path = pool.path().join(permit_file(0));
    let holder = hold_elsewhere(&path, "other");
    assert_eq!(read_record(&path)["pid"], i64::from(holder.pid()));
    assert!(pool.take(0, &owner("wt"), &wall_ms).unwrap().is_none());
    holder.kill();
    let taken = pool.take(0, &owner("wt"), &wall_ms).unwrap();
    assert!(
        taken.is_some(),
        "the OS returned the permit when its holder died"
    );

    // A released (not killed) holder returns it too.
    drop(taken);
    let holder = hold_elsewhere(&path, "other");
    holder.finish();
    assert!(
        take_permit(&path, &owner("wt"), &wall_ms)
            .unwrap()
            .is_some()
    );
}
