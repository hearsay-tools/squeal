//! Foreign marks at the policy's boundary: counts at JavaScript's extremes,
//! duplicate ids, fractional `since`, exec and runner-host marks.

use squeal_daemon::host_pool::Acquired;
use squeal_presence::host::pool::{ExecMark, PoolMark, write_mark};
use squeal_scheduler::capacity::host::Kind;

use crate::common::*;

fn holder(id: &str, grant: u64) -> PoolMark {
    PoolMark {
        id: id.into(),
        want: grant,
        grant,
        since: None,
        project: None,
        slow: false,
        least: None,
        cores: None,
        background: None,
        exec: None,
    }
}

/// A second file stating `mark`'s id, as a renamed or hand-made file would.
fn write_copy(rt: &Runtime, name: &str, mark: &PoolMark) {
    std::fs::write(rt.pool().join(name), mark.body()).unwrap();
}

#[test]
fn counts_at_u64_max_saturate_without_overflow_and_refuse() {
    let rt = Runtime::new("extreme");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, in_project(config("a", 4), "repo", 4));
    let mut huge = holder("huge", u64::MAX);
    huge.background = Some(u64::MAX);
    huge.least = Some(u64::MAX);
    huge.since = Some(1e300);
    huge.project = Some(squeal_presence::host::pool::ProjectCap {
        id: "repo".into(),
        slots: u64::MAX,
    });
    write_mark(&rt.pool(), &huge).unwrap();
    let mut twin = huge.clone();
    twin.id = "twin".into();
    twin.since = Some(-1e300);
    write_mark(&rt.pool(), &twin).unwrap();
    write_copy(&rt, "pool.mark.copy", &twin);
    for kind in [Kind::Checkpoint, Kind::Backlog] {
        let got = pools.acquire(inc, 1, ask(4, 1, kind));
        assert!(busy(&got), "{kind:?}: {got:?}");
    }
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2, 3]), Vec::<usize>::new());
}

#[test]
fn duplicate_ids_count_every_grant_as_typescript_sums_them() {
    let rt = Runtime::new("dupes");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, in_project(config("a", 6), "repo", 4));
    let mut one = holder("dup", 1);
    one.project = Some(squeal_presence::host::pool::ProjectCap {
        id: "repo".into(),
        slots: 4,
    });
    write_mark(&rt.pool(), &one).unwrap();
    let mut two = one.clone();
    two.grant = 2;
    two.want = 2;
    write_copy(&rt, "pool.mark.other", &two);
    let (_, grant) = staged(pools.acquire(inc, 1, checkpoint(4)));
    assert_eq!(grant, 1, "the project's 4 less both files' 3");
}

#[test]
fn a_fractional_since_is_floored_and_exec_and_runner_host_marks_count() {
    let rt = Runtime::new("since");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, config("a", 4));
    let mut exec = holder("exec.0123456789abcdef", 1);
    exec.exec = Some(ExecMark {
        pid: 1,
        permit_index: Some(3),
        worktree_id: "w".into(),
        command: "npm test".into(),
    });
    write_mark(&rt.pool(), &exec).unwrap();
    let mut remote = holder("runner-host:/r", 0);
    remote.want = 2;
    remote.since = Some(clock.now() as f64 - 1_000.5);
    write_mark(&rt.pool(), &remote).unwrap();
    // Shares of 4: the older runner-host waiter 2, then us 1 beside the
    // exec's held 1; we leave its 2 free.
    let got = pools.acquire(inc, 1, checkpoint(4));
    let Acquired::Staged { grant, .. } = got else {
        panic!("{got:?}")
    };
    assert_eq!(grant, 1);
}
