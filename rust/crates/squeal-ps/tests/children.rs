//! `below` keeps the source's insertion order, stack traversal and JavaScript PID keys.
#![forbid(unsafe_code)]

use squeal_ps::model::measure::below;
use squeal_ps::{ProcessRow, ProcessTable};

fn row(pid: f64, ppid: f64) -> ProcessRow {
    ProcessRow {
        pid,
        ppid,
        comm: "node".into(),
        state: None,
        start_ticks: 1.0,
        cpu_ticks: 0.0,
        child_ticks: None,
        nice: 0.0,
        uid: None,
    }
}

#[test]
fn stack_order_overlapping_roots_cycles_and_replaced_rows() {
    let table: ProcessTable = [
        (2.0, 1.0),
        (3.0, 1.0),
        (4.0, 2.0),
        (5.0, 2.0),
        (6.0, 3.0),
        (7.0, 7.0),
        (8.0, 9.0),
        (9.0, 8.0),
        // Replacement retains PID 3's original position in the table.
        (3.0, 2.0),
    ]
    .into_iter()
    .map(|(pid, ppid)| row(pid, ppid))
    .collect();
    assert_eq!(below(&table, &[1.0]), [1.0, 2.0, 5.0, 4.0, 3.0, 6.0]);
    assert_eq!(
        below(&table, &[2.0, 1.0, 2.0]),
        [2.0, 5.0, 4.0, 3.0, 6.0, 1.0]
    );
    assert_eq!(below(&table, &[7.0, 8.0, 99.0]), [99.0, 8.0, 9.0, 7.0]);
    assert!(below(&table, &[]).is_empty());
}

#[test]
fn signed_zero_nan_payloads_and_fractional_pids_keep_same_value_zero_keys() {
    let nan = f64::from_bits(0x7ff8_0000_0000_0042);
    let table: ProcessTable = [
        row(1.5, -0.0),
        row(2.5, 0.0),
        row(3.5, nan),
        row(4.5, f64::NAN),
        row(5.5, f64::INFINITY),
        row(6.5, -1.5),
    ]
    .into_iter()
    .collect();
    assert_eq!(below(&table, &[-0.0, 0.0]), [0.0, 2.5, 1.5]);
    assert_eq!(below(&table, &[-0.0])[0].to_bits(), 0.0_f64.to_bits());
    let out = below(&table, &[nan, f64::NAN]);
    assert_eq!(out.len(), 3);
    assert!(out[0].is_nan());
    assert_eq!(out[1..], [4.5, 3.5]);
    assert_eq!(
        below(&table, &[-1.5, f64::INFINITY]),
        [f64::INFINITY, 5.5, -1.5, 6.5]
    );
}

#[test]
fn unrelated_siblings_do_not_change_selected_tree_or_order() {
    let table: ProcessTable = [row(3.0, 2.0), row(4.0, 2.0), row(5.0, 3.0)]
        .into_iter()
        .chain((100..10_100).map(|pid| row(f64::from(pid), 1.0)))
        .collect();
    assert_eq!(below(&table, &[2.0]), [2.0, 4.0, 3.0, 5.0]);
    let siblings = below(&table, &[1.0]);
    assert_eq!(siblings.len(), 10_001);
    assert_eq!(siblings[0..3], [1.0, 10_099.0, 10_098.0]);
    assert_eq!(siblings.last(), Some(&100.0));
}
