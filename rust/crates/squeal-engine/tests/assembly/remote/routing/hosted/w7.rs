//! W7: a local `values` table that changes between planning and dispatch.
//! The test arms a gate on the local launch in the owner step that launched
//! the tier; the launch's next call waits while the test writes the next
//! table, and the peer sends it before that call's reply. The engine drains
//! events after each local call, so the destination ask is the first
//! consumer: its sizes show that the engine read the table.
//!
//! Stable parity (TS 0.1.812): the destination ask reads the latest local
//! table at admission (`remote/lane.ts:1221`, `remote/admission.ts:269`);
//! a return's permits keep the width staged at launch
//! (`scheduler/local-permits.ts:55-90`).
use super::*;
use squeal_scheduler::Allocation;

/// Steps until the owner launches the tier, arms the gate at once, then
/// steps until a local call waits on it. Returns the launched allocation.
fn gate_after_launch(t: &Scratch, o: &mut Owner, e: &mut WorktreeEngine) -> Allocation {
    let start = Instant::now();
    let launched = loop {
        assert!(start.elapsed() < Duration::from_secs(12), "{}", calls(t));
        assert!(o.step(e).is_none(), "{}", calls(t));
        if let Some(tier) = e.active_tier() {
            assert_eq!(tier.files.len(), 4, "{tier:?}");
            break tier.allocation;
        }
    };
    fs::write(t.0.join("hold-here"), "").unwrap();
    o.until(t, e, |_| calls(t).contains(" gated "));
    assert!(admits(t).is_empty(), "armed too late: {}", calls(t));
    launched
}
/// Writes table 3/3 for the waiting call, then lets it answer.
fn change_and_release(t: &Scratch) {
    fs::write(
        t.0.join("widths-next"),
        squeal_json::to_string(&table(3, 3)),
    )
    .unwrap();
    fs::remove_file(t.0.join("hold-here")).unwrap();
}
fn launch(t: &Scratch, o: &Owner, loss: &str) -> WorktreeEngine {
    fs::write(t.0.join("local-peer"), "").unwrap();
    let peer = peer(t, Value::Null);
    let e = with_capacity(t, entry("local", loss), peer, Some(&o.seat));
    e.wake_remote(true).unwrap();
    e
}
/// The values event came after the gate and before the ask, never expired.
fn consumed_before_the_ask(t: &Scratch) {
    let calls = calls(t);
    assert!(!calls.contains("gate expired"), "{calls}");
    let at = |s: &str| calls.find(s).expect(&calls);
    assert!(
        at(" gated ") < at(" values") && at(" values") < at(" admit "),
        "{calls}"
    );
}

/// Planned and launched under 2/2; the table becomes 3/3 before the ask.
/// The ask and the run take the new table from one view: want and least
/// agree and the destination runs at its grant. The launched selection is
/// not replanned (stable does the same).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_table_change_after_launch_sizes_the_destination_ask() {
    let t = Scratch::new("hosted-w7-remote");
    let mut o = Owner::new(Cap::Host, true);
    let mut e = launch(&t, &o, "not-run");
    assert_eq!(
        gate_after_launch(&t, &mut o, &mut e),
        Allocation::Remote(None)
    );
    change_and_release(&t);
    let batches = o.all(&t, &mut e);
    uncancelled(&t, &batches);
    consumed_before_the_ask(&t);
    let calls = calls(&t);
    assert_eq!(admits(&t), ["background want=3 least=3"], "{calls}");
    let ran = format!("there fast workers=3 {}", FILES.join(","));
    assert_eq!(runs(&t), [ran], "{calls}");
    assert!(o.asks.is_empty() && o.agent.demands.is_empty());
    e.shutdown().unwrap();
}

/// The same change, then the destination is lost: the return keeps the
/// width staged at launch (2/2 on two free host slots), whole and once.
/// Its `workers` option stays 2 under the new floor 3; what a real Vitest
/// run starts there is outside this fake (W1, W6).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_return_after_a_table_change_keeps_its_launch_width() {
    let t = Scratch::new("hosted-w7-return");
    fs::write(t.0.join("lose-admit"), "").unwrap();
    let mut o = Owner::new(Cap::Two, true);
    let mut e = launch(&t, &o, "local");
    assert_eq!(
        gate_after_launch(&t, &mut o, &mut e),
        Allocation::Remote(None)
    );
    change_and_release(&t);
    let batches = o.all(&t, &mut e);
    uncancelled(&t, &batches);
    consumed_before_the_ask(&t);
    let calls = calls(&t);
    assert_eq!(admits(&t), ["background want=3 least=3"], "{calls}");
    let returned = |d: &(Purpose, usize, usize, host::Kind)| {
        matches!(d, (Purpose::Return(_), 2, 2, host::Kind::Backlog))
    };
    assert!(
        o.agent.demands.len() == 1 && returned(&o.agent.demands[0]),
        "{:?}",
        o.agent.demands
    );
    let ran = format!("here fast workers=2 {}", FILES.join(","));
    assert_eq!(runs(&t), [ran], "{calls}");
    assert_eq!(o.at_result, Some((local(2), 2)));
    o.until(&t, &mut e, |o| o.usage() == local(0) && o.agent.held() == 0);
    e.shutdown().unwrap();
}

/// Direct: the table changes while the planner's host demand is pending.
/// No local call runs while it waits, so nothing can drain the table; the
/// peer sends it only in answer to the run, whose options were already
/// fixed at the planned and claimed width. The tier runs whole at 2.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_table_change_while_a_direct_tier_waits_cannot_reach_it() {
    let t = Scratch::new("hosted-w7-direct");
    let mut o = Owner::new(Cap::Two, true);
    o.agent.hold = true;
    fs::write(t.0.join("local-peer"), "").unwrap();
    let peer = peer(&t, Value::Null);
    vitest(&t, r#","remote":{"alwaysLocal":["**/*.test.mjs"]}"#);
    let mut e = with_capacity(&t, entry("local", "not-run"), peer, Some(&o.seat));
    e.wake_remote(true).unwrap();
    o.until(&t, &mut e, |o| !o.agent.demands.is_empty());
    let table = squeal_json::to_string(&table(3, 3));
    fs::write(t.0.join("widths-next"), table).unwrap();
    let quiet = calls(&t);
    o.idle(&t, &mut e, 300);
    assert_eq!(calls(&t), quiet, "no local call while the demand waits");
    o.agent.hold = false;
    let batches = o.all(&t, &mut e);
    uncancelled(&t, &batches);
    assert!(
        o.asks.iter().all(|a| (a.want, a.least) == (2, 2)),
        "{:?}",
        o.asks
    );
    assert_eq!(o.agent.answers, [2]);
    let trace = calls(&t);
    let after = &trace[quiet.len()..];
    let lines: Vec<_> = after
        .lines()
        .map(|l| l.split_once(' ').unwrap().1)
        .collect();
    assert_eq!(lines[..2], ["here run", "values"], "{trace}");
    let ran = format!("here fast workers=2 {}", FILES.join(","));
    assert_eq!(runs(&t), [ran], "{trace}");
    e.shutdown().unwrap();
}
