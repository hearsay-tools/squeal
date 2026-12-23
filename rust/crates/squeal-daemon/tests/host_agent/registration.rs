//! Registration repairs (378 r1): a refused registration keeps its worktree
//! and CPU readers for the retry, and a duplicate registration of a bridge
//! root changes nothing.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use squeal_daemon::host_pool::Worktree;
use squeal_daemon::host_pool::agent::{RECHECK_MS, Standing};
use squeal_presence::host::HostEnv;
use squeal_scheduler::capacity::host::{HostCpu, TreeCpu};

use crate::common::{Runtime, busy_elsewhere};
use crate::rig::*;

/// A CPU reader that counts its reads: a read proves the pool got it.
struct Counted(Arc<AtomicUsize>);

impl TreeCpu for Counted {
    fn read(&mut self) -> Option<f64> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Some(0.0)
    }
    fn reset(&mut self) {}
}

impl HostCpu for Counted {
    fn read(&mut self) -> Option<f64> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Some(0.0)
    }
}

fn measured(runtime: &std::path::Path, id: &str, slots: usize) -> (Worktree, Arc<AtomicUsize>) {
    let reads = Arc::new(AtomicUsize::new(0));
    let worktree = Worktree {
        env: HostEnv {
            xdg_runtime_dir: Some(runtime.to_string_lossy().into_owned()),
            xdg_config_home: None,
            home: None,
        },
        config: config(id, slots),
        tree: Some(Box::new(Counted(reads.clone()))),
        host: Some(Box::new(Counted(reads.clone()))),
    };
    (worktree, reads)
}

#[test]
fn a_refused_registration_keeps_its_cpu_readers_through_repeated_failures() {
    let rt = Runtime::new("ag-readers");
    let runtime = rt.0.join("runtime");
    fs::write(&runtime, b"a file, not a directory").unwrap();
    let mut rig = Rig::new(4);
    let a = rig.admit();
    let (worktree, reads) = measured(&runtime, "a", 2);
    let standing = rig.agent.register(a.root(), worktree);
    assert!(
        matches!(standing, Some(Standing::Failed(_))),
        "{standing:?}"
    );
    // Still failing at the first retry: the worktree comes back again.
    rig.hold(RECHECK_MS, |_| ());
    assert!(matches!(
        rig.agent.standing(a.root()),
        Some(Standing::Failed(_))
    ));
    assert_eq!(rig.agent.counts().registrations, 2);
    assert_eq!(reads.load(Ordering::SeqCst), 0, "no pool has read them");
    // The directory is fixed: the next retry registers with the same readers.
    fs::remove_file(&runtime).unwrap();
    fs::create_dir(&runtime).unwrap();
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
    rig.hold(RECHECK_MS, |_| ());
    assert_eq!(rig.agent.standing(a.root()), Some(Standing::Served));
    assert!(
        reads.load(Ordering::SeqCst) > 0,
        "the pool reads the original sources"
    );
}

#[test]
fn a_conflicting_registration_keeps_its_cpu_readers_until_it_joins() {
    let rt = Runtime::new("ag-readers2");
    let mut rig = Rig::new(8);
    let live = rig.admit();
    rig.register(&live, &rt, config("w", 2));
    let other = rig.admit();
    let (worktree, reads) = measured(&rt.0, "w", 3);
    assert_eq!(
        rig.agent.register(other.root(), worktree),
        Some(Standing::Conflict)
    );
    rig.hold(RECHECK_MS, |_| ());
    assert_eq!(rig.agent.standing(other.root()), Some(Standing::Conflict));
    drop(live);
    rig.round();
    assert_eq!(rig.agent.standing(other.root()), Some(Standing::Served));
    assert!(reads.load(Ordering::SeqCst) > 0);
}

#[test]
fn a_duplicate_registration_of_a_served_root_changes_neither_limits_nor_driver() {
    let rt = Runtime::new("ag-dup");
    let mut rig = Rig::new(8);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 4));
    let pending = offer(&mut a, rig.now(), backlog(4)).unwrap();
    assert_eq!((pending.wait, pending.most), (true, Some(4)));
    // The same bridge root again, with other settings and a live demand.
    let again = crate::common::worktree(&rt, config("a", 1));
    assert_eq!(rig.agent.register(a.root(), again), Some(Standing::Served));
    assert_eq!(rig.agent.counts().registrations, 1, "no second attempt");
    let pending = offer(&mut a, rig.now(), backlog(4)).unwrap();
    assert_eq!(pending.most, Some(4), "the bridge keeps the first limits");
    rig.round();
    let running = launch(&mut a, rig.now(), backlog(4), 4).unwrap();
    assert_eq!(running.allocation, squeal_scheduler::Allocation::Local(4));
    rig.round();
    assert_eq!(
        mark(&rt, "a").unwrap().1,
        4,
        "the driver keeps the first settings"
    );
    ack(&mut a, rig.now());
    rig.round();
}

#[test]
fn a_duplicate_registration_of_a_waiting_root_keeps_its_conflict_and_settings() {
    let rt = Runtime::new("ag-dupwait");
    let mut rig = Rig::new(8);
    let live = rig.admit();
    rig.register(&live, &rt, config("w", 2));
    let mut other = rig.admit();
    assert_eq!(
        rig.register(&other, &rt, config("w", 3)),
        Standing::Conflict
    );
    let pending = offer(&mut other, rig.now(), backlog(3)).unwrap();
    assert_eq!((pending.wait, pending.most), (true, Some(3)));
    // Settings that would join the live pool: still the first registration.
    let matching = crate::common::worktree(&rt, config("w", 2));
    assert_eq!(
        rig.agent.register(other.root(), matching),
        Some(Standing::Conflict)
    );
    assert_eq!(rig.agent.counts().registrations, 2, "no new attempt");
    rig.hold(RECHECK_MS, |now| {
        let grant = offer(&mut other, now, backlog(3)).unwrap();
        assert_eq!((grant.wait, grant.most), (true, Some(3)));
    });
    assert_eq!(rig.agent.standing(other.root()), Some(Standing::Conflict));
    assert_eq!(
        rig.agent.counts().registrations,
        3,
        "the retry keeps its cadence"
    );
    // The live root retires: the first settings (three slots) register.
    drop(live);
    rig.round();
    let running = launch(&mut other, rig.now(), backlog(3), 3).unwrap();
    assert_eq!(running.allocation, squeal_scheduler::Allocation::Local(3));
    rig.round();
    assert_eq!(mark(&rt, "w").unwrap().1, 3);
}

#[test]
fn a_duplicate_after_the_admission_dropped_keeps_nothing() {
    let rt = Runtime::new("ag-dupdrop");
    let mut rig = Rig::new(4);
    let mut a = rig.admit();
    let root = a.root();
    rig.register(&a, &rt, config("a", 2));
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    launch(&mut a, rig.now(), backlog(2), 2).unwrap();
    rig.round();
    assert_eq!(busy_elsewhere(&rt, &[0, 1]), vec![0, 1]);
    // Dropped with its claim; a duplicate arrives before the agent's round.
    drop(a);
    let again = crate::common::worktree(&rt, config("a", 1));
    assert_eq!(rig.agent.register(root, again), Some(Standing::Served));
    rig.round();
    assert!(busy_elsewhere(&rt, &[0, 1]).is_empty());
    assert!(mark(&rt, "a").is_none());
    assert_eq!(rig.agent.tracked(), 0);
    let late = crate::common::worktree(&rt, config("a", 2));
    assert_eq!(
        rig.agent.register(root, late),
        None,
        "retired: nothing kept"
    );
    assert_eq!(rig.agent.tracked(), 0);
    assert!(rig.agent.incarnation(root).is_none());
}
