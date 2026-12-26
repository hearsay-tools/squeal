//! What waits beside a first part, and the results of other worktrees.
use super::*;
use squeal_engine::outcomes::{Check, Known, Outcome, Provenance, State};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};

/// Another worktree has a pass at every key, but only from now on.
fn answers(e: &mut WorktreeEngine) -> Arc<AtomicBool> {
    let there = Arc::new(AtomicBool::new(false));
    let seen = there.clone();
    let pass = |key: &String| Known {
        key: Some(key.clone()),
        run: Provenance {
            worktree: "another".into(),
            run_id: "its-1".into(),
            revision: 1,
            commit: None,
            dirty: false,
        },
        recorded_at: 1,
        remote: None,
        states: vec![State {
            check: Check::File,
            outcome: Outcome::Pass,
            duration_ms: None,
            location: None,
            summary: None,
            fingerprint: None,
        }],
    };
    e.dormant_results(move |files| {
        let files = files.iter().filter(|_| seen.load(Relaxed));
        Ok(files.map(|(f, key)| (f.clone(), pass(key))).collect())
    });
    there
}

/// Two edited tests wait beside a first part, and new settings move their
/// keys. Somebody asked for a run of one, so that one runs. The other takes the
/// result that another worktree has by now, as the rest does.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_that_somebody_asked_for_is_not_answered_by_another_worktree() {
    let (t, mut e, mut log) = listed("asked");
    let there = answers(&mut e);
    // Nothing starts: the machine is busy.
    let busy = |e: &mut WorktreeEngine| {
        e.step_with(0, 1000, |_| None, |_| {}).unwrap();
        if let Some((token, _)) = e.pending() {
            e.ack(token).unwrap();
        }
    };
    edit(&t, &mut e, "t06.mjs");
    edit(&t, &mut e, "t07.mjs");
    until(|| {
        busy(&mut e);
        let files = e.status().files;
        let queued = files.iter().filter(|f| f.phase == Some(Phase::Queued));
        e.control().ready && queued.count() == 2
    });
    let asked = e.inventory_files().find(|f| f.path == test(6)).unwrap();
    e.request_forced(&[asked], 0).unwrap();
    (CHANGES[4].1)(&t);
    edit(&t, &mut e, "t05.mjs");
    until(|| {
        busy(&mut e);
        e.partial_inventory()
    });
    there.store(true, Relaxed);
    log.rest(&mut e);
    assert_eq!(log.runs, [[test(5)], [test(6)]]);
    let whose = |n| {
        let files = e.status().files;
        let file = files.into_iter().find(|f| f.file.path == test(n)).unwrap();
        (file.current, file.known.unwrap().run.worktree == "another")
    };
    assert_eq!([whose(6), whose(7)], [(true, false), (true, true)]);
    assert_as_fresh(&t, e);
}
