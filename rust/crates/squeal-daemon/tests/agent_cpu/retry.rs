//! A sole registration refused for minutes: no pool is served, so no round
//! samples while it waits, and the retry that succeeds must not let the
//! pool's first reads start from a sample taken before the gap.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use squeal_daemon::host_pool::agent::{RECHECK_MS, Standing};

use crate::common::Runtime;
use crate::rig::*;

/// Two minutes of failing retries every 2 s on an idle host; then the host
/// has 10 busy cores for 2 s and the directory is usable at the next retry.
fn wait_two_minutes(rig: &mut Rig, a: &squeal_scheduler::capacity::Admission, fix: impl FnOnce()) {
    let reads = rig.reads();
    let registrations = rig.agent.counts().registrations;
    for _ in 0..59 {
        rig.advance(RECHECK_MS);
        rig.round();
        assert!(!matches!(
            rig.agent.standing(a.root()),
            Some(Standing::Served)
        ));
    }
    assert_eq!(rig.agent.counts().registrations, registrations + 59);
    assert_eq!(rig.reads(), reads, "no sampling while no pool is served");
    rig.set(Some(2.0), Some(10.0));
    rig.advance(RECHECK_MS);
    fix();
}

fn usable(runtime: &Path) {
    let _ = fs::remove_file(runtime);
    fs::create_dir_all(runtime).unwrap();
    fs::set_permissions(runtime, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn a_retry_after_a_long_failure_activating_known_work_reads_no_pre_gap_host() {
    let rt = Runtime::new("ac-retry-failed");
    let runtime = rt.0.join("runtime");
    fs::write(&runtime, b"a file, not a directory").unwrap();
    let mut rig = Rig::new(Src::Both, 0.0, 0.0);
    let mut a = rig.admit();
    // The edit is known before the registration: the retry that serves the
    // root activates its pool, and reads, inside the registration.
    edit(&mut a, rig.now(), 2);
    rig.round();
    let standing = rig.register_at(&a, &runtime, config("a"));
    assert!(matches!(standing, Standing::Failed(_)), "{standing:?}");
    wait_two_minutes(&mut rig, &a, || usable(&runtime));
    rig.round();
    assert_eq!(rig.agent.standing(a.root()), Some(Standing::Served));
    assert_eq!(rig.weighed(), vec![("a".into(), 2)]);
    rig.advance(1_100);
    // The host's last 1.1 s (10 busy), not the 2-minute average (0.26).
    assert_eq!(demand_at(&mut rig, &runtime, "a", 10), 2, "12 less 10");
}

#[test]
fn a_retry_after_a_long_refusal_looking_at_once_reads_no_pre_gap_host() {
    let rt = Runtime::new("ac-retry-closed");
    let runtime = rt.0.join("runtime");
    // A file where the pool directory goes: refused (Closed).
    usable(&runtime);
    fs::write(runtime.join("squeal"), b"not a directory").unwrap();
    let mut rig = Rig::new(Src::Both, 0.0, 0.0);
    let mut a = rig.admit();
    let standing = rig.register_at(&a, &runtime, config("a"));
    assert!(matches!(standing, Standing::Closed(_)), "{standing:?}");
    wait_two_minutes(&mut rig, &a, || {
        fs::remove_file(runtime.join("squeal")).unwrap();
    });
    // A demand waits for the registration and looks in the round that
    // serves it: the look activates the pool and reads.
    offer(&mut a, rig.now(), backlog(1));
    rig.round();
    assert_eq!(rig.agent.standing(a.root()), Some(Standing::Served));
    assert_eq!(launch(&mut a, rig.now(), backlog(1), None), 1);
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 1)]);
    rig.advance(1_100);
    // The host's 10 over the last 1.1 s less the tree's 2 is 8 beyond the
    // clone, plus A's one held worker (no refresh has measured A yet): 9,
    // three below 12. The 2-minute average (0.26) would grant 10.
    assert_eq!(demand_at(&mut rig, &runtime, "a", 10), 3);
}
