//! 032-394: work a retired engine left `queued` runs once after the next
//! start under `lookup-only` (011 C4 as amended for 011-33), unless a result
//! is known at its key. Debt never moves to another key and the unrelated
//! never-run file stays a lookup-only miss.
use super::*;
use squeal_engine::assembly::Handover;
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

/// The committed inventory of a first scan: no runs under lookup-only.
fn snapshot(t: &Scratch) -> (Seed, String) {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut seed = Seed::default();
    until(|| {
        e.step(0, 1000).unwrap();
        let Some((id, w)) = e.pending() else {
            return false;
        };
        let done = match w {
            Write::Revision(_) => false,
            Write::Inventory(_) => {
                seed.exact = Some(e.inventory_inputs().unwrap());
                true
            }
            Write::Results(_) => panic!("lookup-only ran a first-scan miss"),
        };
        e.ack(id).unwrap();
        done
    });
    let ledger = e.ledger();
    seed.revision = ledger.number();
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

fn restart(t: &Scratch, seed: Seed, owed: Vec<(TestFileRef, Option<String>)>) -> WorktreeEngine {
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

fn owed(e: &WorktreeEngine) -> Vec<(TestFileRef, String)> {
    e.owed_rows()
        .map(|(f, k)| (f.clone(), k.to_owned()))
        .collect()
}

/// The first capture after start already carries the debt (no NULL window).
fn first_inventory_owes(e: &mut WorktreeEngine, expected: &[(TestFileRef, String)]) {
    until(|| {
        e.step(0, 1000).unwrap();
        let Some((id, w)) = e.pending() else {
            return false;
        };
        let inventory = matches!(w, Write::Inventory(_));
        if inventory {
            assert_eq!(owed(e), expected);
        }
        e.ack(id).unwrap();
        inventory
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn owed_work_runs_once_after_restart_under_lookup_only() {
    let t = lookup_only();
    let (seed, key) = snapshot(&t);
    let mut e = restart(&t, seed, vec![(a(), Some(key.clone()))]);
    first_inventory_owes(&mut e, &[(a(), key.clone())]);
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
    assert!(phase(&e, "a.test.mjs").is_some(), "{:?}", e.status());
    assert_eq!(phase(&e, "b.test.mjs"), None, "the dormant miss stays idle");
    let handed = e.handover();
    assert!(
        handed
            .claimed
            .iter()
            .chain(&handed.queued)
            .any(|r| *r == (a(), key.clone())),
        "{handed:?}"
    );
    let batch = result(&mut e, 0);
    assert_eq!(batch.files.len(), 1, "{batch:?}");
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    assert!(owed(&e).is_empty(), "a result at the key settles the debt");
    assert_eq!(key_of(&e, "a.test.mjs"), key);
    // Once: no second tier, nothing left to hand over.
    for _ in 0..50 {
        assert!(pump(&mut e, 0).is_none());
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(e.active_tier().is_none());
    assert_eq!(e.handover(), Handover::default());
    assert_eq!(phase(&e, "b.test.mjs"), None);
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
    for _ in 0..50 {
        assert!(pump(&mut e, 0).is_none());
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(e.active_tier().is_none());
    assert_eq!(
        (phase(&e, "a.test.mjs"), phase(&e, "b.test.mjs")),
        (None, None)
    );
    assert_eq!(e.handover(), Handover::default());
    e.shutdown().unwrap();
}

/// A listed file pending at another key still runs on a miss (395
/// d51c72d6). The old key is never kept: the first proven miss consumes the
/// debt, and the intent is queued at the new key until its result.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn owed_at_another_key_runs_on_a_miss_without_moving_the_debt() {
    let t = lookup_only();
    let (seed, _) = snapshot(&t);
    let mut e = restart(&t, seed, vec![(a(), Some("stale".into()))]);
    published(&mut e);
    let key = key_of(&e, "a.test.mjs");
    assert_eq!(owed(&e), [(a(), key)], "queued at the proven key only");
    let batch = result(&mut e, 0);
    assert_eq!(batch.files.len(), 1, "{batch:?}");
    assert!(owed(&e).is_empty());
    assert_eq!(phase(&e, "b.test.mjs"), None);
    e.shutdown().unwrap();
}

/// A file no longer listed is dropped without a run.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn owed_but_removed_is_dropped() {
    let t = lookup_only();
    let (seed, _) = snapshot(&t);
    let gone = TestFileRef::new("app", "gone.test.mjs");
    let mut e = restart(&t, seed, vec![(gone, Some("k".into()))]);
    ready(&mut e);
    for _ in 0..50 {
        assert!(pump(&mut e, 0).is_none());
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(e.active_tier().is_none());
    assert!(owed(&e).is_empty());
    assert_eq!(e.handover(), Handover::default());
    e.shutdown().unwrap();
}

/// A key a revision withdrew (NULL) proves nothing: the debt runs once on a
/// miss at the key the inventory proves, and is queued there until then.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn withdrawn_key_debt_runs_once_on_a_miss() {
    let t = lookup_only();
    let (seed, key) = snapshot(&t);
    let mut e = restart(&t, seed, vec![(a(), None)]);
    assert_eq!(
        e.handover().unkeyed,
        [a()],
        "unrun debt survives a retirement"
    );
    published(&mut e);
    assert_eq!(owed(&e), [(a(), key)]);
    let batch = result(&mut e, 0);
    assert_eq!(batch.files.len(), 1, "{batch:?}");
    assert!(owed(&e).is_empty());
    assert_eq!(e.handover(), Handover::default());
    assert_eq!(phase(&e, "b.test.mjs"), None);
    e.shutdown().unwrap();
}
