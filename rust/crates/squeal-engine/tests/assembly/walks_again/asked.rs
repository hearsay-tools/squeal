//! What waits beside a first part, and the results of other worktrees.
use super::*;
use squeal_engine::outcomes::{Check, Known, Outcome, Provenance, State};
use squeal_scheduler::{Ask, Grant};
use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    },
};

fn pass(key: &str) -> Known {
    Known {
        key: Some(key.into()),
        run: Provenance {
            worktree: "another".into(),
            run_id: "its-1".into(),
            revision: 1,
            commit: None,
            dirty: false,
        },
        recorded_at: 1,
        seen_at: None,
        remote: None,
        states: vec![State {
            check: Check::File,
            outcome: Outcome::Pass,
            duration_ms: None,
            location: None,
            summary: None,
            fingerprint: None,
        }],
    }
}

/// Another worktree has a pass at every key, but only from now on.
fn answers(e: &mut WorktreeEngine) -> Arc<AtomicBool> {
    let there = Arc::new(AtomicBool::new(false));
    let seen = there.clone();
    e.dormant_results(move |files| {
        let files = files.iter().filter(|_| seen.load(Relaxed));
        Ok(files.map(|(f, key)| (f.clone(), pass(key))).collect())
    });
    there
}

/// Nothing starts: the machine is busy.
fn busy(e: &mut WorktreeEngine) {
    e.step_with(0, 1000, |_| None, |_| {}).unwrap();
    if let Some((token, _)) = e.pending() {
        e.ack(token).unwrap();
    }
}

/// Two edited tests wait beside a first part, and new settings move their
/// keys. Somebody asked for a run of one, so that one runs. The other takes the
/// result that another worktree has by now, as the rest does.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_that_somebody_asked_for_is_not_answered_by_another_worktree() {
    let (t, mut e, mut log) = listed("asked");
    let there = answers(&mut e);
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

/// How often the store was read, and whether another worktree's passes are in
/// it. They can go between two reads.
fn store(e: &mut WorktreeEngine, there: fn(usize) -> bool) -> Arc<AtomicUsize> {
    let reads = Arc::new(AtomicUsize::new(0));
    let count = reads.clone();
    e.dormant_results(move |files| {
        let there = there(count.fetch_add(1, Relaxed));
        let files = files.iter().filter(|_| there);
        Ok(files.map(|(f, key)| (f.clone(), pass(key))).collect())
    });
    reads
}

/// Edited tests that have no result yet. Nothing starts.
fn queued(name: &str, edited: &[usize]) -> (Scratch, WorktreeEngine, Log) {
    let (t, mut e, log) = listed(name);
    for n in edited {
        edit(&t, &mut e, &format!("t{n:02}.mjs"));
    }
    until(|| {
        busy(&mut e);
        let files = e.status().files;
        let queued = files.iter().filter(|f| f.phase == Some(Phase::Queued));
        e.control().ready && queued.count() == edited.len()
    });
    (t, e, log)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_request_takes_what_is_in_the_store_but_not_for_a_forced_run() {
    let (t, mut e, mut log) = queued("stored", &[6, 7]);
    let forced = e.inventory_files().find(|f| f.path == test(6)).unwrap();
    e.request_forced(&[forced], 0).unwrap();
    store(&mut e, |_| true);
    assert!(e.take_stored().unwrap());
    log.rest(&mut e);
    assert_eq!(log.runs, [[test(6)]]);
    assert_as_fresh(&t, e);
}

/// The other worktree has moved on between the look and the listing.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_result_that_is_gone_at_the_listing_is_not_taken() {
    let (t, mut e, mut log) = queued("stored-gone", &[6, 7]);
    let reads = store(&mut e, |read| read == 0);
    assert!(e.take_stored().unwrap());
    log.rest(&mut e);
    assert_eq!(reads.load(Relaxed), 2);
    let mut ran = log.runs.concat();
    ran.sort();
    assert_eq!(ran, [test(6), test(7)]);
    assert_as_fresh(&t, e);
}

/// However many files have no result: one read, and no listing.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_request_without_a_hit_lists_nothing() {
    let (t, mut e, mut log) = queued("stored-none", &[6, 7]);
    let reads = store(&mut e, |_| false);
    let withdrawals = e.status_view().withdrawals();
    assert!(!e.take_stored().unwrap());
    assert!(e.control().ready);
    assert_eq!(e.status_view().withdrawals(), withdrawals);
    assert_eq!(reads.load(Relaxed), 1);
    log.rest(&mut e);
    assert_eq!(log.runs.concat().len(), 2);
    assert_as_fresh(&t, e);
}

/// A listing would drop a run that is prepared and not sent yet, and it would
/// count as crashed.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_request_waits_for_a_run_that_is_about_to_start() {
    let (t, mut e, mut log) = queued("stored-claim", &[4, 5, 6, 7, 8]);
    store(&mut e, |_| true);
    e.require_claims();
    // Room for one run, of at most four files.
    let (mut claim, mut room) = (None, 1);
    until(|| {
        let grant = |ask: Ask| {
            let free = std::mem::take(&mut room) > 0;
            free.then(|| Grant::local(ask.want))
        };
        e.step_with(0, 1000, grant, |_| {}).unwrap();
        claim = e.pending_claim();
        claim.is_some()
    });
    let refused = e.take_stored().unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::WouldBlock);
    let (run, files) = claim.unwrap();
    e.send_prepared(run, true).unwrap();
    assert!(e.take_stored().unwrap());
    log.rest(&mut e);
    let sent: BTreeSet<_> = files.into_keys().map(|f| f.path).collect();
    assert_eq!(log.ran(), names(&sent));
    assert_eq!(log.runs.len(), 1);
    assert!(e.status().files.iter().all(|f| f.current));
    assert_as_fresh(&t, e);
}

/// The first listing already judged this run. Sending its claim back through
/// the same listing once more makes live hooks lose their current evidence.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_peer_failure_at_start_is_checked_before_the_first_claim() {
    let t = Scratch::new("confirm");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.require_claims();
    e.dormant_results(|files| {
        Ok(files
            .iter()
            .map(|(f, key)| {
                let mut k = pass(key);
                k.states[0].outcome = Outcome::Fail;
                (f.clone(), k)
            })
            .collect())
    });
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((id, _)) = e.pending() {
            e.ack(id).unwrap();
        }
        e.pending_claim().is_some()
    });
    let (seq, keys) = e.pending_claim().unwrap();
    assert_eq!(keys.len(), 1);
    for (f, key) in keys {
        assert_eq!(e.share_claim(&f, &key), Some((true, Some("its-1".into()))));
    }
    e.send_prepared(seq, true).unwrap();
    let run = result(&mut e, 0);
    assert_eq!(run.files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}
