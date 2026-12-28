//! Terminal writes must not wait on admission, discovery or conflict resolution.
#[path = "terminal/fixture.rs"]
mod fixture;
use fixture::*;
use squeal_engine::{
    assembly::{WorktreeEngine, Write},
    outcomes::{Decision, End},
};
use std::path::Path;

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn report_under_merge_hold_settles_once() {
    let t = Scratch::new();
    let mut e = t.block();
    assert!(e.pending_run().is_none());
    let tier = e.active_tier().unwrap().clone();
    let logs = t.logs();
    t.conflict();
    e.reconcile();
    e.step_granted(1, 2000).unwrap();
    let Some((revision, Write::Revision(_))) = e.pending() else {
        panic!("expected conflict pass")
    };
    // While the conflict pass waits on its writer, the runner completes.
    t.release();
    until(|| {
        e.step_granted(1, 2001).unwrap();
        !e.control().executing
    });
    e.ack(revision).unwrap();
    assert!(e.control().conflict);
    let token = terminal(&mut e);
    let (_, Write::Results(batch)) = e.pending().unwrap() else {
        unreachable!()
    };
    assert_run(&e, &logs, End::Completed);
    let file = &batch.files[0];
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
    assert_run(&e, &logs, End::Completed);
    assert_eq!(e.learned(), Some(&observed));
    assert_eq!(e.active_tier(), Some(&tier));
    assert!(!e.control().idle_due);
    assert!(logs.is_dir());
    e.ack(token).unwrap();
    assert!(e.control().conflict);
    assert!(e.ack(token).is_err());
    assert!(e.active_tier().is_none());
    assert!(e.pending_run().is_none());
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
    // A single retry can now stand: the held report already taught keying
    // about the dynamic import. It gets fresh launch facts and private logs.
    t.resolve();
    e.set_idle(false);
    e.reconcile();
    until(|| {
        e.step_granted(4_200_004, 10_000).unwrap();
        if let Some((id, write)) = e.pending() {
            if let Write::Results(batch) = write {
                assert_eq!(batch.run.run_id, "terminal-2");
                assert_eq!(batch.files[0].decision, Decision::Accepted);
                let run = e.pending_run().unwrap();
                assert_eq!(run.started_at, 10_000);
                assert_ne!(run.log_dir, logs);
                e.ack(id).unwrap();
                return true;
            }
            e.ack(id).unwrap();
        }
        false
    });
    e.shutdown().unwrap();
}

fn assert_run(e: &WorktreeEngine, logs: &Path, end: End) {
    let run = e.pending_run().expect("missing dispatch facts");
    let Some((_, Write::Results(batch))) = e.pending() else {
        panic!("run without results")
    };
    assert!(std::ptr::eq(run.batch, batch));
    assert_eq!(batch.end, end);
    assert_eq!(batch.files[0].decision, Decision::Stale);
    assert_eq!(batch.run.run_id, "terminal-1");
    assert_eq!(batch.run.revision, 0);
    assert_eq!(batch.files.len(), 1);
    assert_eq!(batch.files[0].file.project, "app");
    assert_eq!(batch.files[0].file.path, "blocked.test.mjs");
    assert_eq!(run.started_at, 1000);
    assert_eq!(run.log_dir, logs);
    assert!(logs.is_dir());
}

fn retry_and_ack(e: &mut WorktreeEngine, logs: &Path, end: End) {
    let token = terminal(e);
    assert_run(e, logs, end);
    assert!(e.ack(token + 1).is_err());
    e.step_granted(3, 4000).unwrap();
    assert_run(e, logs, end);
    assert_eq!(e.pending_run().unwrap().batch.at, 3000);
    let ended = e.active_tier().unwrap().id;
    e.ack(token).unwrap();
    assert!(e.pending_run().is_none());
    assert!(!logs.exists());
    // An edit can have started before its result was saved.
    assert!(e.active_tiers().all(|t| t.id != ended));
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn cancellation_retains_dispatch_facts() {
    let t = Scratch::new();
    let mut e = t.block();
    let logs = t.logs();
    t.conflict();
    e.reconcile();
    e.step_granted(1, 2000).unwrap();
    e.ack(e.pending().unwrap().0).unwrap();
    assert!(e.control().executing && e.control().conflict);
    e.cancel().unwrap();
    t.release();
    retry_and_ack(&mut e, &logs, End::Cancelled);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn missing_root_loss_retains_dispatch_facts() {
    let t = Scratch::new();
    let mut e = t.block();
    let logs = t.logs();
    // A JS child can recursively mkdir the graph/coverage parents on exit.
    // Its spelling must resolve to these logs but not name the public path.
    let graph = std::fs::read_to_string(t.0.join("tmp/graph")).unwrap();
    let writer = Path::new(&graph).parent().unwrap();
    assert!(writer.canonicalize().unwrap().starts_with(&logs));
    assert!(!writer.starts_with(&logs));
    let alias = writer.ancestors().find(|p| p.is_symlink()).unwrap();
    std::fs::rename(t.0.join("repo"), t.0.join("missing")).unwrap();
    t.release();
    until(|| {
        e.step_granted(1, 2000).unwrap();
        assert!(e.pending().is_none());
        e.control().last_loss.is_some()
    });
    retry_and_ack(&mut e, &logs, End::Lost);
    // While this handle is retiring, even a late recursive mkdir cannot
    // resurrect the public name. An already reaped host has no link left.
    if alias.is_symlink() {
        assert!(std::fs::create_dir_all(writer.join("cov-0")).is_err());
        assert!(!logs.exists());
    }
    e.shutdown().unwrap();
    assert!(alias.symlink_metadata().is_err());
    assert!(!logs.exists());
    assert!(!writer.exists());
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn relisting_cannot_rewrite_the_selection() {
    let t = Scratch::new();
    let mut e = t.block();
    let logs = t.logs();
    t.release();
    // Change the inventory after the run but before verification and result ack.
    until(|| {
        e.step_granted(1, 2000).unwrap();
        !e.control().executing
    });
    std::fs::rename(
        t.0.join("repo/blocked.test.mjs"),
        t.0.join("repo/new.test.mjs"),
    )
    .unwrap();
    e.reconcile();
    retry_and_ack(&mut e, &logs, End::Completed);
    assert_eq!(e.status().files[0].file.path, "new.test.mjs");
    e.shutdown().unwrap();
}
