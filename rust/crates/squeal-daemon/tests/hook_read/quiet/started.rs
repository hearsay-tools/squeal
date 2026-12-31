//! 032-606: a run that starts beside a read is no damage, and damage is still
//! noticed: only then does the next publication write every row again.
use super::*;
use crate::{
    test_news::cache::Epoch,
    writer::{Effect, Job, Priority},
};
use std::{sync::Arc, time::Duration};

/// One write as the engine makes it, which names what it changed.
fn engine_writes(bed: &Bed, sql: &'static str, effect: fn() -> Effect) {
    let root = bed.r.root.clone();
    let job = Job::journal(root.clone(), Priority::Edit, move |tx, _| {
        tx.execute(sql, [&root])?;
        Ok(((), effect()))
    });
    let writer = bed.r.writers.writer(StoreKind::Main);
    let done = writer.submit(job).unwrap().wait_until(end());
    assert!(matches!(done, crate::writer::Completion::Committed(())));
}

const QUEUED: &str = "UPDATE main.test_file_keys SET pending='queued' WHERE worktree_id=?";
const RUNNING: &str = "UPDATE main.test_file_keys SET pending='running' WHERE worktree_id=?";

fn claimed() -> Effect {
    Effect::Files {
        dirty: FILES.map(|f| TestFileRef::new("p", f)).into(),
        inventory: None,
    }
}

/// All queued in a store that is known to be whole, and the engine's copy.
fn queued() -> (Bed, Evidence) {
    let bed = Bed::new();
    engine_writes(&bed, QUEUED, || Effect::Verified);
    // With decoded results the epoch outlives a second without writes.
    let pin = bed.agents[0].consumer.clone();
    let decoded = writer::snapshot(&bed.r.scratch, StoreKind::Main, |tx| {
        test_news::cache::project(tx, &pin, bed.at, None, None, false).map(drop)
    });
    decoded.unwrap();
    let evidence = bed.r.read(|tx| bed.evidence(tx, false, false));
    assert!(whole(&bed) && read(&bed, &evidence).is_ok());
    (bed, evidence)
}

fn read(bed: &Bed, evidence: &Evidence) -> io::Result<()> {
    let external = bed.r.inputs(bed.at, true);
    let pin = &bed.agents[0].consumer;
    writer::snapshot(&bed.r.scratch, StoreKind::Main, |tx| {
        external.status(tx, pin, Some(evidence)).map(drop)
    })
}

/// Whether the next edit may write its own rows alone.
fn whole(bed: &Bed) -> bool {
    let epoch: Arc<Epoch> = writer::snapshot(&bed.r.scratch, StoreKind::Main, |tx| {
        Ok(writer::epoch(tx).unwrap())
    })
    .unwrap();
    epoch.verified.contains(bed.r.root.as_str())
}

#[test]
fn a_starting_run_leaves_the_store_trusted() {
    let (bed, before) = queued();
    engine_writes(&bed, RUNNING, claimed);
    let error = read(&bed, &before).unwrap_err();
    assert!(published(&error), "{error:?}");
    assert!(whole(&bed));
    // The next read has the engine's copy of after the start.
    let after = bed.r.read(|tx| bed.evidence(tx, false, false));
    read(&bed, &after).unwrap();
    assert!(whole(&bed));
    // As when the engine has planned a run whose claim still waits.
    engine_writes(&bed, QUEUED, claimed);
    assert!(published(&read(&bed, &after).unwrap_err()) && whole(&bed));
    bed.r.writers.close().unwrap();
}

#[test]
fn a_phase_that_stays_wrong_is_damage() {
    let (bed, before) = queued();
    engine_writes(&bed, RUNNING, claimed);
    assert!(published(&read(&bed, &before).unwrap_err()));
    std::thread::sleep(Duration::from_millis(600));
    // A hook's own mark says nothing of the rows, so the time goes on.
    engine_writes(&bed, "DELETE FROM meta WHERE key=?", || Effect::Settlement);
    assert!(published(&read(&bed, &before).unwrap_err()) && whole(&bed));
    std::thread::sleep(Duration::from_millis(600));
    let error = read(&bed, &before).unwrap_err();
    assert!(!published(&error), "{error:?}");
    assert!(!whole(&bed));
    bed.r.writers.close().unwrap();
}

#[test]
fn a_run_that_starts_later_begins_its_own_time() {
    let (bed, before) = queued();
    engine_writes(&bed, RUNNING, claimed);
    assert!(published(&read(&bed, &before).unwrap_err()));
    std::thread::sleep(Duration::from_millis(1100));
    engine_writes(&bed, RUNNING, claimed);
    assert!(published(&read(&bed, &before).unwrap_err()) && whole(&bed));
    bed.r.writers.close().unwrap();
}

#[test]
fn wrong_keys_and_results_are_damage_at_once() {
    for sql in [
        "UPDATE main.test_file_keys SET key='other' WHERE worktree_id=?",
        "DELETE FROM main.test_file_keys WHERE path='a.js' AND worktree_id=?",
        "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity) VALUES(?,999,'pass','current')",
    ] {
        let (bed, before) = queued();
        engine_writes(&bed, sql, claimed);
        let error = read(&bed, &before).unwrap_err();
        assert!(!published(&error), "{sql}: {error:?}");
        assert!(!whole(&bed), "{sql}");
        bed.r.writers.close().unwrap();
    }
}
