//! 032-394: work a retired engine left `queued` runs once after the next
//! start under `lookup-only` (011 C4 as amended for 011-33), unless the
//! planner's own hit decision settles it. The unrelated never-run file stays
//! a lookup-only miss. Debt is kept until a complete inventory resolves it
//! (011-491) and never moves to another key.
use super::*;
use squeal_engine::assembly::{Claimed, Handover};
use squeal_engine::outcomes::{Check, Known, State};
use squeal_store::repos::TestFileRef;

fn lookup_only() -> Scratch {
    let t = Scratch::new("owed");
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#,
    );
    t.write(
        "b.test.mjs",
        "import test from 'node:test';test('unrelated',()=>{})",
    );
    t
}

fn ready(e: &mut WorktreeEngine) {
    until(|| {
        assert!(pump(e, 0).is_none(), "{:?}", e.status());
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        e.status().ready
    });
}

/// No tier starts for a while.
fn idle(e: &mut WorktreeEngine) {
    for _ in 0..50 {
        assert!(pump(e, 0).is_none(), "{:?}", e.status());
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(e.active_tier().is_none());
}

/// Step until published, acknowledging only non-result writes.
fn published(e: &mut WorktreeEngine) {
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        match e.pending() {
            Some((_, Write::Results(_))) => true,
            Some((id, _)) => {
                e.ack(id).unwrap();
                false
            }
            None => e.status().ready,
        }
    });
}

/// The restart seed a journal would load from this engine's commits.
pub(crate) fn seed_of(e: &WorktreeEngine, known: bool) -> Seed {
    let ledger = e.ledger();
    let mut seed = Seed {
        revision: ledger.number(),
        ..Seed::default()
    };
    seed.rows = ledger
        .present()
        .map(|id| {
            (
                ledger.paths().require(id).unwrap().to_vec(),
                ledger.record(id).unwrap().clone(),
            )
        })
        .collect();
    seed.rows.sort_by(|a, b| b.0.cmp(&a.0));
    if known {
        seed.known = e
            .status()
            .files
            .into_iter()
            .filter_map(|f| Some((f.file, f.known?)))
            .collect();
    }
    seed
}

/// The committed inventory of a first scan: no runs under lookup-only.
fn snapshot(t: &Scratch) -> (Seed, String) {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut exact = None;
    until(|| {
        e.step(0, 1000).unwrap();
        let Some((id, w)) = e.pending() else {
            return false;
        };
        let done = match w {
            Write::Revision(_) | Write::Kept(..) => false,
            Write::Inventory(_) => {
                exact = Some(e.inventory_inputs().unwrap());
                true
            }
            Write::Results(_) => panic!("lookup-only ran a first-scan miss"),
        };
        e.ack(id).unwrap();
        done
    });
    let mut seed = seed_of(&e, false);
    seed.exact = exact;
    let key = key_of(&e, "a.test.mjs");
    e.shutdown().unwrap();
    (seed, key)
}

fn key_of(e: &WorktreeEngine, path: &str) -> String {
    e.status()
        .files
        .into_iter()
        .find(|f| f.file.path == path)
        .unwrap()
        .key
}

pub(crate) fn restart(t: &Scratch, seed: Seed, owed: Vec<TestFileRef>) -> WorktreeEngine {
    let mut reg = t.reg();
    reg.incarnation = "restart".into();
    let mut e = WorktreeEngine::start(reg, seed, 0).unwrap();
    e.owe(owed);
    e
}

fn a() -> TestFileRef {
    TestFileRef::new("app", "a.test.mjs")
}

fn phase(e: &WorktreeEngine, path: &str) -> Option<Phase> {
    e.status()
        .files
        .into_iter()
        .find(|f| f.file.path == path)
        .unwrap()
        .phase
}

/// The first capture after start already carries the debt at the key it
/// writes (no NULL window), before any publish or ack.
fn first_inventory_owes(e: &mut WorktreeEngine, key: &str) {
    until(|| {
        e.step(0, 1000).unwrap();
        let Some((id, w)) = e.pending() else {
            return false;
        };
        let inventory = matches!(w, Write::Inventory(_));
        if inventory {
            assert!(e.owes(&a(), Some(key)), "pre-ack capture drops the debt");
            assert_eq!(e.handover().inherited, [a()], "and a stop keeps it");
        }
        e.ack(id).unwrap();
        inventory
    });
}

/// One run of `a` at `key`, then nothing.
fn runs_once(e: &mut WorktreeEngine, key: &str) {
    let batch = result(e, 0);
    assert_eq!(batch.files.len(), 1, "{batch:?}");
    assert_eq!(batch.files[0].file, a());
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    assert!(
        !e.owes(&a(), Some(key)),
        "a result at the key settles the debt"
    );
    assert_eq!(key_of(e, "a.test.mjs"), key);
    idle(e);
    assert_eq!(e.handover(), Handover::default());
    assert_eq!(phase(e, "b.test.mjs"), None, "the dormant miss stays idle");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn owed_work_runs_once_and_an_accepted_unacked_result_is_not_replayed() {
    let t = lookup_only();
    let (seed, key) = snapshot(&t);
    let mut e = restart(&t, seed, vec![a()]);
    first_inventory_owes(&mut e, &key);
    // Step until dispatched, acknowledging only non-result writes.
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        match e.pending() {
            Some((_, Write::Results(_))) => true,
            Some((id, _)) => {
                e.ack(id).unwrap();
                false
            }
            None => e.active_tier().is_some(),
        }
    });
    let handed = e.handover();
    let claimed = |c: &Claimed| c.file == a() && c.key == key && !c.run.is_empty();
    let queued = handed.queued.contains(&(a(), key.clone()));
    assert!(handed.claimed.iter().any(claimed) || queued, "{handed:?}");
    runs_once(&mut e, &key);
    // The writer committed that result and its witness; the ack was lost and
    // the row was marked again. The next start's own hit settles it.
    let seed = seed_of(&e, true);
    e.shutdown().unwrap();
    let mut e = restart(&t, seed, vec![a()]);
    ready(&mut e);
    idle(&mut e);
    assert!(!e.owes(&a(), Some(&key)));
    assert_eq!(e.handover(), Handover::default());
    e.shutdown().unwrap();
}

/// Control: the same restart without inherited rows runs nothing.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn without_owed_rows_a_restart_stays_lookup_only() {
    let t = lookup_only();
    let (seed, _) = snapshot(&t);
    let mut e = restart(&t, seed, vec![]);
    ready(&mut e);
    idle(&mut e);
    assert_eq!(
        (phase(&e, "a.test.mjs"), phase(&e, "b.test.mjs")),
        (None, None)
    );
    assert_eq!(e.handover(), Handover::default());
    e.shutdown().unwrap();
}

/// A known result at the key that the planner does not trust (here an
/// unknown observation in its states) is no settlement: the debt runs once.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_untrusted_result_at_the_key_does_not_settle_the_debt() {
    let t = lookup_only();
    let (mut seed, key) = snapshot(&t);
    let probe = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let worktree = probe.worktree().to_owned();
    probe.shutdown().unwrap();
    let file = |outcome| State {
        check: Check::File,
        outcome,
        duration_ms: None,
        location: None,
        summary: None,
        fingerprint: None,
    };
    let known = Known {
        key: Some(key.clone()),
        run: squeal_engine::outcomes::Provenance {
            worktree,
            run_id: "partial-1".into(),
            revision: seed.revision,
            commit: None,
            dirty: false,
        },
        recorded_at: 0,
        seen_at: None,
        remote: None,
        states: vec![file(Outcome::Unknown)],
    };
    seed.known = vec![(a(), known)];
    let mut e = restart(&t, seed, vec![a()]);
    first_inventory_owes(&mut e, &key);
    published(&mut e);
    assert_ne!(
        e.handover(),
        Handover::default(),
        "owed at the proven key until it runs"
    );
    runs_once(&mut e, &key);
    e.shutdown().unwrap();
}

/// A file no longer listed is dropped without a run.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn owed_but_removed_is_dropped() {
    let t = lookup_only();
    let (seed, _) = snapshot(&t);
    let gone = TestFileRef::new("app", "gone.test.mjs");
    let mut e = restart(&t, seed, vec![gone.clone()]);
    ready(&mut e);
    idle(&mut e);
    assert!(!e.owes(&gone, None));
    assert_eq!(e.handover(), Handover::default());
    e.shutdown().unwrap();
}

/// Unmade createdByRun inputs: a complete inventory proves no reusable key
/// (0.1.812 `requeueFile` skips it), so the debt is dropped, never run.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_complete_inventory_drops_debt_for_unmade_inputs() {
    let t = lookup_only();
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"runtimeFiles":[{"project":"app","tests":["a.test.mjs"],"paths":["made"],"createdByRun":true}],"coverage":{"enabled":false}}"#,
    );
    let (seed, _) = snapshot(&t);
    let mut e = restart(&t, seed, vec![a()]);
    until(|| {
        e.step(0, 1000).unwrap();
        let Some((id, w)) = e.pending() else {
            return false;
        };
        let inventory = matches!(w, Write::Inventory(_));
        if inventory {
            assert!(!e.owes(&a(), None), "an unkeyed row is not owed");
        }
        e.ack(id).unwrap();
        inventory
    });
    ready(&mut e);
    idle(&mut e);
    assert_eq!(phase(&e, "a.test.mjs"), None);
    assert_eq!(e.handover(), Handover::default());
    e.shutdown().unwrap();
}

#[path = "owed/tentative.rs"]
mod tentative;
