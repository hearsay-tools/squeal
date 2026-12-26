//! 032-775. A first part names the inputs of its own tests. What the others
//! read, and Git ignores, has not gone from the disk for that.
use super::edit_first::{begun, edit, test};
use super::first_part::{Log, blocked, release, restart, stopped};
use super::*;
use squeal_engine::assembly::ExactInputs;
use std::collections::BTreeSet;

/// What tests read that Git ignores: a file by its name, and one in a folder.
const FILE: &str = "left.log";
const INNER: &str = "cache/left.txt";

/// A store that has learned from runs that these tests read these files.
fn known(name: &str, reads: &[(usize, &str)]) -> (Scratch, Seed) {
    let (t, mut seed) = stopped(name, 0);
    let mut observed = vec![];
    t.write(".gitignore", "*.log\ncache/\n");
    fs::create_dir(t.0.join("repo/cache")).unwrap();
    for (n, path) in reads {
        t.write(path, "1");
        let read = format!(
            "import test from 'node:test';import {{readFileSync}} from 'node:fs';import './t{n:02}.mjs';test('x',()=>{{readFileSync('{path}')}});"
        );
        t.write(&test(*n), &read);
        observed.push(object! {
            "testFile"=>object!{"project"=>"app","path"=>test(*n)},
            "paths"=>array![*path],
            "directories"=>array![]
        });
    }
    let observed = object! {"observed"=>squeal_json::Value::Array(observed.into())};
    seed.observed = Some(observed.clone());
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
    let mut exact = None;
    until(|| {
        exact = pump(&mut e).or(exact.take());
        let s = e.status();
        s.ready && !s.running && s.files.iter().all(|f| f.phase != Some(Phase::Queued))
    });
    let seed = stop(e, exact, observed);
    watched(&seed, reads);
    (t, seed)
}

/// The store has their rows, and their names among the exact inputs.
#[track_caller]
fn watched(seed: &Seed, reads: &[(usize, &str)]) {
    for path in reads.iter().map(|r| r.1.as_bytes()) {
        assert!(seed.rows.iter().any(|r| r.0 == path));
        assert!(seed.exact.as_ref().unwrap().names.iter().any(|n| n == path));
    }
}

/// One step. The exact inputs, if it published an inventory.
fn pump(e: &mut WorktreeEngine) -> Option<ExactInputs> {
    e.step(0, 1000).unwrap();
    let (token, write) = e.pending()?;
    let list = matches!(write, Write::Inventory(_));
    let exact = list.then(|| e.inventory_inputs().unwrap());
    e.ack(token).unwrap();
    exact
}

/// What the store has of this engine for the next one.
fn stop(e: WorktreeEngine, exact: Option<ExactInputs>, observed: squeal_json::Value) -> Seed {
    let ledger = e.ledger();
    let row = |id| {
        let name = ledger.paths().require(id).unwrap().to_vec();
        (name, ledger.record(id).unwrap().clone())
    };
    let mut rows: Vec<_> = ledger.present().map(row).collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    let seed = Seed {
        revision: ledger.number(),
        rows,
        exact,
        observed: Some(observed),
        ..Seed::default()
    };
    e.shutdown().unwrap();
    seed
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_the_others_read_and_git_ignores_stays_through_a_first_part() {
    for reads in [&[(9, FILE)][..], &[(9, INNER)], &[(9, FILE), (10, INNER)]] {
        let name = format!("ignored-{}-{}", reads.len(), reads[0].1.len());
        let (t, seed) = known(&name, reads);
        let mut e = restart(&t, seed);
        begun(&mut e);
        let before = e.ledger().number();
        edit(&t, &mut e, "t05.mjs");
        let mut log = Log::default();
        log.rest(&mut e);
        let after = e.ledger().number();
        assert_eq!(after, before + 1, "{reads:?}: {:?}", log.lists);
        assert_eq!(log.first_parts(), [[test(5)]], "{reads:?}");
        assert_eq!(log.runs, [[test(5)]], "{reads:?}");
        // A change of it is still an edit.
        t.write(reads[0].1, "2");
        e.reconcile();
        log.until(&mut e, |log, _| log.runs.len() > 1);
        log.rest(&mut e);
        assert_eq!(log.runs[1..], [[test(reads[0].0)]], "{reads:?}");
        e.shutdown().unwrap();
    }
}

/// One changes while the daemon is down, one while the first part runs.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_change_of_what_the_others_read_is_found_beside_a_first_part() {
    let (t, seed) = known("ignored-changes", &[(9, FILE), (10, INNER)]);
    t.write(FILE, "2");
    blocked(&t, 5);
    let mut e = restart(&t, seed);
    begun(&mut e);
    edit(&t, &mut e, "t05.mjs");
    let mut log = Log::default();
    log.until(&mut e, |_, _| t.0.join("tmp/started").exists());
    assert!(e.partial_inventory());
    t.write(INNER, "2");
    e.reconcile();
    release(&t);
    log.rest(&mut e);
    let expected: BTreeSet<_> = [5, 9, 10].map(test).into();
    let ran: BTreeSet<_> = log.runs.iter().flatten().cloned().collect();
    assert_eq!(ran, expected, "{:?}", log.runs);
    assert_eq!(log.runs[0], [test(5)]);
    assert!(log.first_parts().iter().all(|p| *p == [test(5)]));
    e.shutdown().unwrap();
}

/// A stop in the middle leaves the store what the next start needs.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_stop_during_a_first_part_forgets_nothing_that_the_others_read() {
    let reads = [(9, FILE), (10, INNER)];
    let (t, seed) = known("ignored-stop", &reads);
    let observed = seed.observed.clone().unwrap();
    let mut e = restart(&t, seed);
    begun(&mut e);
    edit(&t, &mut e, "t05.mjs");
    let mut exact = None;
    until(|| {
        exact = pump(&mut e);
        exact.is_some()
    });
    assert!(e.partial_inventory());
    let seed = stop(e, exact, observed);
    watched(&seed, &reads);
    let mut e = restart(&t, seed);
    begun(&mut e);
    let before = e.ledger().number();
    edit(&t, &mut e, "t06.mjs");
    Log::default().rest(&mut e);
    assert_eq!(e.ledger().number(), before + 1);
    e.shutdown().unwrap();
}
