use super::busy::{alive, backlog, busy, now, outcome, settle, starts};
use super::*;

// 032-354, 011 C4 step 5: once the edit's re-key queues work in the lane,
// the scheduler cuts the running backlog tier (F0) through its own session.
// F0's whole files keep their results, the rest go back to the queue, and
// the edit's tier runs next, on the listing instance, before the tier would
// have ended. A path no test reads lists but cuts nothing.

fn leaf(batch: &ResultBatch) -> Option<&squeal_engine::outcomes::FileOutcome> {
    batch.files.iter().find(|r| r.file.path == "leaf.test.mjs")
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_cuts_the_backlog_tier_and_its_failure_arrives_first() {
    let t = Scratch::new("busy-yield");
    let mut e = busy(&t, t.reg());
    let f0 = backlog(&t, &mut e);
    // On hold nothing cuts it at the edit itself (`early_cut.rs`).
    e.hold_until(Some(u64::MAX));
    let rev = e.control().revision;
    t.write("leaf.mjs", "export default 2;");
    settle(&mut e, rev);
    e.hold_until(None);
    let both = starts(&t);
    assert_eq!(both.len(), 2);
    // F0's own report: cut, while its slow file still blocks on the gate.
    let cut = outcome(&mut e);
    assert!(t.0.join("gate").exists());
    assert_eq!(cut.end, End::Cancelled);
    // A signal with the scheduler's reason, not a stop.
    assert_eq!(
        cut.failure,
        Some("run cancelled: an edit arrived during a backlog tier".into())
    );
    assert_eq!(cut.files.len(), 3, "F0's batch");
    let decision = |p: &str| {
        cut.files
            .iter()
            .find(|r| r.file.path == p)
            .map(|r| r.decision)
    };
    assert_eq!(decision("other.test.mjs"), Some(Decision::Accepted));
    assert_ne!(decision("slow.test.mjs"), Some(Decision::Accepted));
    assert_ne!(leaf(&cut).map(|r| r.decision), Some(Decision::Accepted));
    assert_ne!(e.active_tier().map(|t| t.id), Some(f0));
    // The edit's tier runs next on H1 and delivers the leaf's failure.
    let next = outcome(&mut e);
    assert!(t.0.join("gate").exists(), "before the backlog would end");
    let l = leaf(&next).unwrap();
    assert_eq!(l.decision, Decision::Accepted);
    assert!(l.states.iter().any(|s| s.outcome == Outcome::Fail));
    // H0 retired after F0's ack; no third instance.
    assert!(!alive(both[0]));
    assert_eq!(starts(&t), both);
    fs::remove_file(t.0.join("gate")).unwrap();
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_unrelated_edit_lists_but_cuts_nothing() {
    let t = Scratch::new("busy-unrelated");
    let mut e = busy(&t, t.reg());
    let _f0 = backlog(&t, &mut e);
    let rev = e.control().revision;
    t.write("notes.txt", "no test reads this");
    settle(&mut e, rev);
    let quiet = Instant::now() + Duration::from_millis(1000);
    while Instant::now() < quiet {
        assert!(pump(&mut e, now()).is_none(), "no cut");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(starts(&t).len() <= 2);
    fs::remove_file(t.0.join("gate")).unwrap();
    let batch = outcome(&mut e);
    assert_eq!(batch.end, End::Completed);
    assert!(
        batch.files.iter().all(|r| r.decision == Decision::Accepted),
        "{:?}",
        batch.files
    );
    e.shutdown().unwrap();
}

/// 032-696. The new file makes every walk doubtful, and the edit has a test of
/// its own. But the open run is judged by the whole listing, and a first part
/// would hold the rest back until that run ends. So everything is listed.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_beside_a_new_file_lists_everything_while_a_run_is_open() {
    let t = Scratch::new("busy-created");
    let mut reg = t.reg();
    reg.whole_listing = 1;
    let mut e = busy(&t, reg);
    let f0 = backlog(&t, &mut e);
    e.hold_until(Some(u64::MAX));
    let rev = e.control().revision;
    t.write("notes.txt", "no test reads this");
    t.write("leaf.mjs", "export default 2;");
    settle(&mut e, rev);
    assert!(!e.partial_inventory());
    assert_eq!(e.status().files.len(), 3);
    assert_eq!(e.active_tier().unwrap().id, f0);
    fs::remove_file(t.0.join("gate")).unwrap();
    let batch = outcome(&mut e);
    for path in ["slow.test.mjs", "other.test.mjs"] {
        let r = batch.files.iter().find(|r| r.file.path == path).unwrap();
        assert_eq!(r.decision, Decision::Accepted, "{path}");
    }
    e.shutdown().unwrap();
}
