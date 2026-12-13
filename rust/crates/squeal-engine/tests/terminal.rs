//! Terminal writes must not wait on admission, discovery or conflict resolution.
#[path = "terminal/fixture.rs"]
mod fixture;
use fixture::*;
use squeal_engine::{
    assembly::Write,
    outcomes::{Decision, End},
};

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn report_under_merge_hold_settles_once() {
    let t = Scratch::new();
    let mut e = t.block();
    let tier = e.active_tier().unwrap().clone();
    let logs = t.logs();
    t.conflict();
    e.reconcile();
    e.step(1, 2000).unwrap();
    let Some((revision, Write::Revision(_))) = e.pending() else {
        panic!("expected conflict pass")
    };
    // While the conflict pass waits on its writer, the runner completes.
    t.release();
    until(|| {
        e.step(1, 2001).unwrap();
        !e.control().executing
    });
    e.ack(revision).unwrap();
    assert!(e.control().conflict);
    let token = terminal(&mut e);
    let (_, Write::Results(batch)) = e.pending().unwrap() else {
        unreachable!()
    };
    assert_eq!(batch.end, End::Completed);
    assert_eq!(batch.files.len(), 1);
    let file = &batch.files[0];
    assert_eq!(file.decision, Decision::Stale);
    assert!(file.states.is_empty());
    assert!(file.transitions.is_empty());
    assert!(file.failures.is_empty());
    let observed = e.learned().unwrap().clone();
    let row = &observed["observed"].as_array().unwrap()[0];
    assert_eq!(row["testFile"]["path"].as_str(), Some("blocked.test.mjs"));
    assert!(
        row["paths"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p.as_str() == Some("runtime.mjs")),
        "{observed:?}"
    );
    let seq = batch.seq;
    e.set_idle(true);
    assert!(e.ack(token + 1).is_err());
    e.step_with(
        4_200_002,
        9000,
        |_| panic!("admission during retry"),
        |_| {},
    )
    .unwrap();
    let Some((retry, Write::Results(batch))) = e.pending() else {
        panic!("lost stale result")
    };
    assert_eq!((retry, batch.seq, batch.at), (token, seq, 3000));
    assert_eq!(e.learned(), Some(&observed));
    assert_eq!(e.active_tier(), Some(&tier));
    assert!(!e.control().idle_due);
    assert!(logs.is_dir());
    e.ack(token).unwrap();
    assert!(e.control().conflict);
    assert!(e.ack(token).is_err());
    assert!(e.active_tier().is_none());
    assert!(!logs.exists());
    assert!(e.control().idle_due);
    assert!(e.status().files[0].known.is_none());
    // Drain any deferred reconcile and re-check the unresolved conflict.
    e.reconcile();
    for _ in 0..5 {
        e.step_with(4_200_003, 9001, |_| panic!("admission under hold"), |_| {})
            .unwrap();
        if let Some((id, write)) = e.pending() {
            assert!(matches!(write, Write::Revision(_)));
            e.ack(id).unwrap();
        }
        assert!(!e.control().running);
        assert!(e.control().conflict);
    }
    e.shutdown().unwrap();
}
