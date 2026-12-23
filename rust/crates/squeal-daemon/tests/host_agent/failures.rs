//! Busy versus pool I/O failure versus a directory in question, and roots
//! the agent never served.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

use squeal_daemon::host_pool::Worktree;
use squeal_daemon::host_pool::agent::Standing;
use squeal_presence::host::HostEnv;
use squeal_scheduler::capacity::host::{Kind as HostKind, TreeCpu};

use crate::common::{Runtime, hold_elsewhere};
use crate::rig::*;

fn private_dir(path: &std::path::Path) {
    fs::create_dir_all(path).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn worktree_at(runtime: &std::path::Path, id: &str) -> Worktree {
    Worktree {
        env: HostEnv {
            xdg_runtime_dir: Some(runtime.to_string_lossy().into_owned()),
            xdg_config_home: None,
            home: None,
        },
        config: config(id, 2),
        tree: None,
        host: None,
    }
}

#[test]
fn busy_permits_wait_while_a_failed_permit_runs_on_clone_accounting() {
    let rt = Runtime::new("ag-fail");
    let mut rig = Rig::new(4);
    let holder = hold_elsewhere(&rt, &[0, 1]);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 2));
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    assert!(
        offer(&mut a, rig.now(), backlog(2)).is_none(),
        "refused waits"
    );
    assert_eq!(rig.agent.stats().failures, 0);
    holder.kill();
    // The permit file is now no database: the next look fails with I/O.
    fs::write(rt.permit(0), vec![b'x'; 4096]).unwrap();
    let mut ran = None;
    rig.hold(2_100, |now| {
        if ran.is_none() {
            ran = launch(&mut a, now, backlog(2), 2);
        }
    });
    let (c, stats) = (rig.agent.counts(), rig.agent.stats());
    assert_eq!((c.busy, c.failed, stats.failures), (1, 1, 1), "{c:?}");
    let ran = ran.expect("a failed pool runs without a grant (C10)");
    assert_eq!(ran.allocation, squeal_scheduler::Allocation::Local(2));
    assert_eq!(rig.agent.counts().staged, 0, "no lease was taken");
    assert_eq!(rig.agent.weights()[0].workers, 2, "its CPU is its own");
    ack(&mut a, rig.now());
    rig.round();
}

#[test]
fn a_moved_or_refused_directory_leaves_the_clone_on_its_own_limits_until_it_works() {
    let rt = Runtime::new("ag-moved");
    let (one, two) = (rt.0.join("one"), rt.0.join("two"));
    private_dir(&one);
    private_dir(&two);
    let link = rt.0.join("link");
    symlink(&one, &link).unwrap();
    let mut rig = Rig::new(4);
    let mut a = rig.admit();
    let standing = rig.agent.register(a.root(), worktree_at(&link, "a"));
    assert_eq!(standing, Some(Standing::Served));
    // The runtime directory now names another real directory.
    fs::remove_file(&link).unwrap();
    symlink(&two, &link).unwrap();
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    let moved = trouble(&mut a, rig.now()).expect("status can say why");
    assert!(moved.contains("one/squeal") && moved.contains("two/squeal"));
    let ran = launch(&mut a, rig.now(), backlog(2), 2).expect("its own limits");
    assert_eq!(ran.allocation, squeal_scheduler::Allocation::Local(2));
    ack(&mut a, rig.now());
    // Back where it was registered, but the pool is now a file: refused.
    fs::remove_file(&link).unwrap();
    symlink(&one, &link).unwrap();
    let (pool, aside) = (one.join("squeal"), one.join("aside"));
    fs::rename(&pool, &aside).unwrap();
    fs::write(&pool, b"not a directory").unwrap();
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    assert!(launch(&mut a, rig.now(), backlog(2), 2).is_some());
    ack(&mut a, rig.now());
    let (c, stats) = (rig.agent.counts(), rig.agent.stats());
    assert_eq!((c.closed, c.busy, stats.failures), (0, 0, 2), "{c:?}");
    // The directory again: the next look stages it, and nothing is wrong.
    fs::remove_file(&pool).unwrap();
    fs::rename(&aside, &pool).unwrap();
    let mut ran = None;
    rig.hold(2_000, |now| {
        if ran.is_none() {
            ran = launch(&mut a, now, backlog(2), 2);
        }
    });
    assert!(ran.is_some());
    assert_eq!(rig.agent.standing(a.root()), Some(Standing::Served));
    assert_eq!(rig.agent.weights()[0].workers, 2);
    assert_eq!(trouble(&mut a, rig.now()), None);
}

/// Why the pool cannot be used, as the owner's next step reads it.
fn trouble(a: &mut squeal_scheduler::capacity::Admission, now: u64) -> Option<String> {
    let decision = a.turn(now).interrupted(None);
    decision.trouble.map(|t| t.to_string())
}

#[test]
fn a_registration_io_failure_answers_failed_and_registers_again_later() {
    let rt = Runtime::new("ag-regfail");
    let runtime = rt.0.join("runtime");
    fs::write(&runtime, b"a file, not a directory").unwrap();
    let mut rig = Rig::new(4);
    let mut a = rig.admit();
    let standing = rig.agent.register(a.root(), worktree_at(&runtime, "a"));
    assert!(
        matches!(standing, Some(Standing::Failed(_))),
        "{standing:?}"
    );
    let first = offer(&mut a, rig.now(), backlog(2)).unwrap();
    assert!(first.wait);
    rig.round();
    assert_eq!(rig.agent.stats().failures, 1);
    let ran = launch(&mut a, rig.now(), backlog(2), 2).expect("C10: runs ungranted");
    assert_eq!(ran.allocation, squeal_scheduler::Allocation::Local(2));
    rig.round();
    ack(&mut a, rig.now());
    // The directory is fixed: the root registers at its 2 s retry.
    fs::remove_file(&runtime).unwrap();
    private_dir(&runtime);
    rig.hold(2_000, |_| ());
    assert_eq!(rig.agent.standing(a.root()), Some(Standing::Served));
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    assert_eq!(rig.agent.counts().staged, 1);
}

/// A process tree whose CPU no one has read yet: a core per worker.
struct Unread;
impl TreeCpu for Unread {
    fn read(&mut self) -> Option<f64> {
        None
    }
    fn reset(&mut self) {}
}

/// Review of 032-556: the run is still going when the pool works again. Its
/// CPUs are then in use for a peer clone too, until its exact ack.
#[test]
fn a_run_that_started_without_the_pool_counts_for_a_peer_once_it_works() {
    let rt = Runtime::new("ag-back");
    let runtime = rt.0.join("runtime");
    fs::write(&runtime, b"a file, not a directory").unwrap();
    // Eight CPUs: background tests of all clones keep below six.
    let measured = |id: &str| Worktree {
        config: config(id, 7),
        tree: Some(Box::new(Unread)),
        ..worktree_at(&runtime, id)
    };
    let mut rig = Rig::new(8);
    let mut a = rig.admit();
    rig.agent.register(a.root(), measured("a"));
    offer(&mut a, rig.now(), backlog(6));
    rig.round();
    launch(&mut a, rig.now(), backlog(6), 6).expect("on its own limits");
    fs::remove_file(&runtime).unwrap();
    private_dir(&runtime);
    rig.hold(2_100, |_| ());
    assert_eq!(rig.agent.standing(a.root()), Some(Standing::Served));
    let mut peer = crate::common::driver(&rig.wall);
    let b = peer.register(measured("b")).unwrap();
    let four = crate::common::ask(4, 1, HostKind::Backlog);
    // Six are in use: the peer gets the one worker of the floor.
    let (lease, grant) = crate::common::staged(peer.acquire(b, 1, four));
    assert_eq!(grant, 1);
    peer.release(lease);
    ack(&mut a, rig.now());
    rig.round();
    let (_, grant) = crate::common::staged(peer.acquire(b, 2, four));
    assert_eq!(grant, 4, "the run ended");
}

#[test]
fn roots_never_served_hold_no_demand_past_its_interest_or_their_admission() {
    let rt = Runtime::new("ag-unknown");
    let mut rig = Rig::new(4);
    let mut a = rig.admit();
    // A demand before the daemon registered the root: held, unanswered.
    let offered = rig.now();
    assert!(offer(&mut a, offered, backlog(2)).unwrap().wait);
    let round = rig.round();
    assert_eq!(rig.agent.standing(a.root()), Some(Standing::Unregistered));
    assert_eq!(rig.agent.tracked(), 2);
    assert_eq!(round.next, Some(offered + 250));
    rig.advance(250);
    rig.round();
    assert_eq!(rig.agent.tracked(), 1, "the lapsed demand is gone");
    assert_eq!(rig.agent.counts().looks, 0);
    drop(a);
    rig.round();
    assert_eq!(rig.agent.tracked(), 0, "retired once, nothing kept");
    // An admission dropped before the daemon registered it keeps nothing.
    let b = rig.admit();
    let root = b.root();
    drop(b);
    let wt = crate::common::worktree(&rt, config("b", 2));
    assert_eq!(rig.agent.register(root, wt), None);
    rig.round();
    assert_eq!(rig.agent.tracked(), 0);
    assert!(rig.agent.incarnation(root).is_none());
}
