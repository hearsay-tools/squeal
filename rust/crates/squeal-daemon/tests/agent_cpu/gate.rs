//! The gate the split feeds: two roots of one clone measuring four cores
//! publish two and two and gate at four, the host counts whole, foreign
//! marks add once, and without a tree there is no gate.

use squeal_scheduler::capacity::Admission;

use crate::common::Runtime;
use crate::rig::*;

/// Two roots of one clone in `rt`, each running an edit on two files,
/// measured over one 10 s refresh window.
fn two(rt: &Runtime, src: Src, tree: f64, host: f64) -> (Rig, Admission, Admission) {
    let mut rig = Rig::new(src, tree, host);
    let (mut a, mut b) = (rig.admit(), rig.admit());
    rig.register(&a, rt, config("a"));
    rig.register(&b, rt, config("b"));
    edit(&mut a, rig.now(), 2);
    edit(&mut b, rig.now(), 2);
    rig.round();
    if src != Src::None {
        rig.refresh();
    }
    (rig, a, b)
}

#[test]
fn four_measured_cores_weighed_two_and_two_gate_at_four_not_eight() {
    let rt = Runtime::new("ac-four");
    let (mut rig, _a, _b) = two(&rt, Src::Tree, 4.0, 0.0);
    assert_eq!(rig.weighed(), vec![("a".into(), 2), ("b".into(), 2)]);
    assert_eq!((cores(&rt, "a"), cores(&rt, "b")), (Some(2.0), Some(2.0)));
    assert_eq!(demand(&mut rig, &rt, "a", 10), 8, "12 less 4");
    // Measured, not one core per worker: six cores read three and three.
    // The grant restarted A's window, so A needs two reads after it.
    rig.set(Some(6.0), None);
    rig.refresh();
    assert_eq!((cores(&rt, "a"), cores(&rt, "b")), (Some(2.0), Some(3.0)));
    rig.refresh();
    assert_eq!((cores(&rt, "a"), cores(&rt, "b")), (Some(3.0), Some(3.0)));
    assert_eq!(demand(&mut rig, &rt, "a", 10), 6, "12 less 6");
}

#[test]
fn a_split_per_root_would_charge_the_clone_twice_and_gate_at_eight() {
    // The control: each root's own agent reads the whole tree.
    let rt = Runtime::new("ac-eight");
    let mut rigs: Vec<(Rig, Admission)> = Vec::new();
    for id in ["a", "b"] {
        let mut rig = Rig::new(Src::Tree, 4.0, 0.0);
        let mut a = rig.admit();
        rig.register(&a, &rt, config(id));
        edit(&mut a, rig.now(), 2);
        rig.round();
        rig.refresh();
        rigs.push((rig, a));
    }
    assert_eq!((cores(&rt, "a"), cores(&rt, "b")), (Some(4.0), Some(4.0)));
    assert_eq!(demand(&mut rigs[0].0, &rt, "a", 10), 4, "12 less 8");
}

#[test]
fn the_host_counts_whole_beside_the_split_trees() {
    let rt = Runtime::new("ac-host");
    // Other processes use 5 cores beside the clone's 4.
    let (mut rig, _a, _b) = two(&rt, Src::Both, 4.0, 9.0);
    assert_eq!((cores(&rt, "a"), cores(&rt, "b")), (Some(2.0), Some(2.0)));
    assert_eq!(
        demand(&mut rig, &rt, "a", 10),
        3,
        "the host's 9, not 4 or 4.5"
    );
}

#[test]
fn foreign_marks_add_to_the_clone_once() {
    let rt = Runtime::new("ac-mixed");
    let (mut rig, _a, _b) = two(&rt, Src::Tree, 4.0, 0.0);
    foreign(&rt, "peer", 1, Some(1.5));
    foreign(&rt, "old", 2, None);
    exec_holder(&rt);
    // 2 + 2 + 1.5 + 2 + 1 = 8.5: four below 12.
    assert_eq!(demand(&mut rig, &rt, "a", 10), 4);
}

#[test]
fn without_a_tree_nothing_is_read_weighed_or_gated() {
    let rt = Runtime::new("ac-none");
    let (mut rig, _a, _b) = two(&rt, Src::None, 4.0, 0.0);
    assert!(rig.weighed().is_empty());
    assert_eq!(rig.agent.cpu_samples(), Some(0));
    assert_eq!(rig.reads(), 0);
    assert_eq!(cores(&rt, "a"), None);
    foreign(&rt, "peer", 0, Some(50.0));
    assert_eq!(demand(&mut rig, &rt, "a", 10), 10, "marks' permits only");
}

#[test]
fn a_tree_without_a_host_gates_on_marks_alone() {
    let rt = Runtime::new("ac-nohost");
    let (mut rig, _a, _b) = two(&rt, Src::Tree, 4.0, 0.0);
    // A host reading would show 40 busy cores; there is none.
    rig.set(Some(4.0), Some(40.0));
    rig.refresh();
    assert_eq!(demand(&mut rig, &rt, "a", 10), 8);
}
