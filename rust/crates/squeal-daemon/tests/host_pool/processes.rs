//! Other processes and the directory: a killed holder's permits come back at
//! once, a partial take keeps the lowest free, and an unsafe pool directory
//! is refused before anything is taken.

use std::os::unix::fs::PermissionsExt;

use squeal_daemon::host_pool::{Acquired, Failed};

use crate::common::*;

#[test]
fn a_killed_holder_frees_its_permits_for_the_next_look() {
    let rt = Runtime::new("crash");
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let inc = register(&mut pools, &rt, config("a", 4));
    let holder = hold_elsewhere(&rt, &[0, 2]);
    let (first, grant) = staged(pools.acquire(inc, 1, checkpoint(4)));
    assert_eq!((grant, pools.permits(first)), (2, Some(vec![1, 3])));
    holder.kill();
    let (second, grant) = staged(pools.acquire(inc, 2, checkpoint(2)));
    assert_eq!((grant, pools.permits(second)), (2, Some(vec![0, 2])));
    // Holder rows name this process and the stored worktree id.
    let record = squeal_presence::host::read_record(&rt.permit(0));
    assert_eq!(record["pid"], i64::from(std::process::id()));
    assert_eq!(record["worktreeId"], "a");
}

#[test]
fn an_unsafe_pool_directory_is_refused_at_registration_and_at_each_look() {
    let rt = Runtime::new("private");
    std::fs::create_dir(rt.pool()).unwrap();
    std::fs::set_permissions(rt.pool(), std::fs::Permissions::from_mode(0o777)).unwrap();
    let clock = Clock::new();
    let mut pools = driver(&clock);
    let got = pools.register(worktree(&rt, config("a", 2)));
    assert!(matches!(got, Err(Failed::Dir(_))), "world-writable");

    std::fs::set_permissions(rt.pool(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let inc = register(&mut pools, &rt, config("a", 2));
    std::fs::set_permissions(rt.pool(), std::fs::Permissions::from_mode(0o757)).unwrap();
    let got = pools.acquire(inc, 1, checkpoint(1));
    assert!(matches!(got, Acquired::Failed(Failed::Dir(_))), "{got:?}");
    std::fs::set_permissions(rt.pool(), std::fs::Permissions::from_mode(0o700)).unwrap();

    // A link in the pool's place is refused, not followed.
    let other = Runtime::new("private-target");
    std::fs::create_dir(other.pool()).unwrap();
    std::fs::set_permissions(other.pool(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let linked = Runtime::new("private-link");
    std::os::unix::fs::symlink(other.pool(), linked.pool()).unwrap();
    assert!(matches!(
        pools.register(worktree(&linked, config("b", 2))),
        Err(Failed::Dir(_))
    ));
}
