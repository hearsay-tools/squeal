//! The split through the real 032-363 driver: marks on disk and the gate.

use squeal_daemon::host_pool::cpu::{CloneSplit, Share};
use squeal_daemon::host_pool::{HostPools, Incarnation, Worktree};
use squeal_presence::host::pool::{ExecMark, PoolMark, write_mark};

use crate::common::*;

/// Registers `id` in `rt` with a new share's readers.
fn root(
    pools: &mut HostPools,
    split: &mut CloneSplit,
    rt: &Runtime,
    id: &str,
) -> (Incarnation, Share) {
    let r = split.readers();
    let inc = pools
        .register(Worktree {
            env: rt.env(),
            config: config(id),
            tree: r.tree,
            host: r.host,
        })
        .unwrap();
    (inc, r.share)
}

/// Two roots of one clone, each running an edit 2 wide, measured once.
struct Two {
    rig: Rig,
    split: CloneSplit,
    wall: Wall,
    pools: HostPools,
    a: (Incarnation, Share),
    b: (Incarnation, Share),
}

impl Two {
    fn new(rt: &Runtime, tree: f64, host: Option<f64>) -> Self {
        let (rig, mut split) = Rig::new(tree, host);
        let wall = Wall::new();
        let mut pools = driver(&wall);
        let a = root(&mut pools, &mut split, rt, "a");
        let b = root(&mut pools, &mut split, rt, "b");
        for (inc, share) in [&a, &b] {
            assert!(pools.running(*inc, 2).is_some());
            split.weigh(share, 2);
        }
        let mut two = Self {
            rig,
            split,
            wall,
            pools,
            a,
            b,
        };
        two.measure();
        two
    }

    /// A sample a second on, then the 10 s refresh tick.
    fn measure(&mut self) {
        self.rig.step(&mut self.split, 1_000.0);
        self.wall.advance(10_000);
        assert!(self.pools.refresh());
    }
}

#[test]
fn two_roots_measuring_four_cores_publish_four_and_gate_at_four() {
    let rt = Runtime::new("four");
    let mut two = Two::new(&rt, 4.0, None);
    assert_eq!((rt.cores("a"), rt.cores("b")), (Some(2.0), Some(2.0)));
    assert_eq!(grant(two.pools.acquire(two.a.0, 1, backlog(10))), 8);
}

#[test]
fn each_root_reading_the_whole_tree_would_gate_at_eight() {
    // The control: a split per root charges the clone twice.
    let rt = Runtime::new("whole");
    let wall = Wall::new();
    let mut pools = driver(&wall);
    let mut rigs = Vec::new();
    let mut incs = Vec::new();
    for id in ["a", "b"] {
        let (rig, mut split) = Rig::new(4.0, None);
        let (inc, share) = root(&mut pools, &mut split, &rt, id);
        assert!(pools.running(inc, 2).is_some());
        split.weigh(&share, 2);
        rig.step(&mut split, 1_000.0);
        rigs.push((rig, split));
        incs.push(inc);
    }
    wall.advance(10_000);
    pools.refresh();
    assert_eq!((rt.cores("a"), rt.cores("b")), (Some(4.0), Some(4.0)));
    assert_eq!(grant(pools.acquire(incs[0], 1, backlog(10))), 4);
}

#[test]
fn the_host_is_counted_whole_beside_split_trees() {
    let rt = Runtime::new("host");
    let mut two = Two::new(&rt, 4.0, Some(4.0));
    assert_eq!(grant(two.pools.acquire(two.a.0, 1, backlog(10))), 8);
    // Other processes take 5 more cores: the host's 9 gate, not 4 or 4.5.
    two.rig.set(Some(4.0), Some(9.0));
    two.rig.step(&mut two.split, 1_000.0);
    two.wall.advance(1_000);
    assert_eq!(grant(two.pools.acquire(two.b.0, 1, backlog(10))), 3);
}

#[test]
fn a_failed_read_keeps_the_last_measurement_and_recovers() {
    let rt = Runtime::new("failed");
    let mut two = Two::new(&rt, 4.0, None);
    two.rig.set(None, None);
    two.measure();
    assert_eq!((rt.cores("a"), rt.cores("b")), (Some(2.0), Some(2.0)));
    two.rig.set(Some(6.0), None);
    two.measure();
    // The window spans the failure: still the last measurement.
    assert_eq!(rt.cores("a"), Some(2.0));
    two.measure();
    assert_eq!((rt.cores("a"), rt.cores("b")), (Some(3.0), Some(3.0)));
}

#[test]
fn without_a_source_there_is_no_gate_and_no_cores() {
    let rt = Runtime::new("none");
    let mono = Mono::default();
    let mut split = CloneSplit::new(None, mono.clock());
    let wall = Wall::new();
    let mut pools = driver(&wall);
    let (a, _) = root(&mut pools, &mut split, &rt, "a");
    assert!(pools.running(a, 2).is_none());
    foreign(&rt, "peer", 0, Some(50.0));
    assert_eq!(grant(pools.acquire(a, 1, backlog(10))), 10);
    assert_eq!(rt.cores("a"), None);
}

#[test]
fn a_tree_without_a_host_gates_on_marks_alone() {
    let rt = Runtime::new("nohost");
    let (rig, mut split) = Rig::new(4.0, None);
    let wall = Wall::new();
    let mut pools = driver(&wall);
    let (a, share) = root(&mut pools, &mut split, &rt, "a");
    assert!(pools.running(a, 2).is_some());
    split.weigh(&share, 2);
    rig.step(&mut split, 1_000.0);
    wall.advance(10_000);
    pools.refresh();
    assert_eq!(rt.cores("a"), Some(4.0));
    foreign(&rt, "peer", 0, Some(5.5));
    // 4 + 5.5 below 12 takes three.
    assert_eq!(grant(pools.acquire(a, 1, backlog(10))), 3);
}

#[test]
fn mixed_foreign_marks_add_to_the_clone_once() {
    let rt = Runtime::new("mixed");
    let mut two = Two::new(&rt, 4.0, None);
    foreign(&rt, "peer", 1, Some(1.5));
    foreign(&rt, "old", 2, None);
    let mut exec = holder("exec.0123456789abcdef", 1, None);
    exec.exec = Some(ExecMark {
        pid: 1,
        permit_index: Some(14),
        worktree_id: "w".into(),
        command: "npm test".into(),
    });
    write_mark(&rt.pool(), &exec).unwrap();
    // 2 + 2 + 1.5 + 2 + 1 = 8.5: four below 12.
    assert_eq!(grant(two.pools.acquire(two.a.0, 1, backlog(10))), 4);
}

#[test]
fn a_shrink_resets_its_root_and_keeps_the_siblings_window() {
    let rt = Runtime::new("shrink");
    let mut two = Two::new(&rt, 4.0, None);
    let (lease, got) = lease(two.pools.acquire(two.a.0, 1, checkpoint(4)));
    assert_eq!(got, 4);
    // A runs its edit's 2 and the lease's 4.
    two.split.weigh(&two.a.1, 6);
    two.rig.step(&mut two.split, 1_000.0);
    assert_eq!(two.pools.shrink(lease, 2), 2);
    two.split.weigh(&two.a.1, 4);
    two.measure();
    // A's window starts at the shrink: 4 of 6 workers of 4 cores.
    let a = rt.cores("a").unwrap();
    assert!((a - 8.0 / 3.0).abs() < 0.01, "{a}");
    // B's spans both: 1 core, then 4/3. Different windows do not sum to 4.
    let b = rt.cores("b").unwrap();
    assert!((b - 7.0 / 6.0).abs() < 0.01, "{b}");
}

#[test]
fn two_incarnations_of_one_root_keep_one_share() {
    let rt = Runtime::new("overlap");
    let (rig, mut split) = Rig::new(4.0, None);
    let wall = Wall::new();
    let mut pools = driver(&wall);
    let (first, share) = root(&mut pools, &mut split, &rt, "a");
    let (second, joined) = root(&mut pools, &mut split, &rt, "a");
    // The driver dropped the joining incarnation's readers.
    assert!(share.live() && !joined.live());
    split.weigh(&joined, 8);
    let (b, b_share) = root(&mut pools, &mut split, &rt, "b");
    assert!(pools.running(second, 2).is_some());
    assert!(pools.running(b, 2).is_some());
    split.weigh(&share, 2);
    split.weigh(&b_share, 2);
    rig.step(&mut split, 1_000.0);
    wall.advance(10_000);
    pools.refresh();
    assert_eq!((rt.cores("a"), rt.cores("b")), (Some(2.0), Some(2.0)));
    assert!(pools.retire(first));
    assert!(share.live(), "the surviving incarnation keeps the pool");
    assert!(pools.retire(second));
    assert!(!share.live());
}

#[test]
fn roots_in_different_directories_split_one_tree() {
    let (one, other) = (Runtime::new("dir1"), Runtime::new("dir2"));
    let (rig, mut split) = Rig::new(4.0, None);
    let wall = Wall::new();
    let mut pools = driver(&wall);
    let (a, sa) = root(&mut pools, &mut split, &one, "a");
    let (b, sb) = root(&mut pools, &mut split, &other, "b");
    for (inc, share) in [(a, &sa), (b, &sb)] {
        assert!(pools.running(inc, 2).is_some());
        split.weigh(share, 2);
    }
    rig.step(&mut split, 1_000.0);
    wall.advance(10_000);
    pools.refresh();
    assert_eq!((one.cores("a"), other.cores("b")), (Some(2.0), Some(2.0)));
}

#[test]
fn a_retired_root_leaves_its_part_to_the_survivor_from_the_next_window() {
    let rt = Runtime::new("retire");
    let mut two = Two::new(&rt, 4.0, None);
    assert!(two.pools.retire(two.b.0));
    assert!(!two.b.1.live());
    two.measure();
    assert_eq!(rt.cores("a"), Some(4.0));
    assert_eq!(rt.cores("b"), None);
}

fn holder(id: &str, grant: u64, cores: Option<f64>) -> PoolMark {
    PoolMark {
        id: id.into(),
        want: grant,
        grant,
        since: None,
        project: None,
        slow: false,
        least: None,
        cores,
        background: Some(0),
        exec: None,
    }
}

fn foreign(rt: &Runtime, id: &str, grant: u64, cores: Option<f64>) {
    write_mark(&rt.pool(), &holder(id, grant, cores)).unwrap();
}
