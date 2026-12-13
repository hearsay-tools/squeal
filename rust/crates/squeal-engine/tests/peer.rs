//! A second worktree learns a dynamic import after this worktree settled.
#[path = "peer/admission.rs"]
mod admission;
#[path = "peer/config.rs"]
mod config;
#[path = "peer/fixture.rs"]
mod fixture;
use fixture::*;
use squeal_engine::{
    assembly::{Seed, WorktreeEngine, Write},
    keying::GlobListings,
    outcomes::{Decision, End},
};
use squeal_json::{Value, array, object};
use std::io::ErrorKind;

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_growth_rekeys_like_restart() {
    let t = Scratch::new(true);
    let mut w = t.start("w", "first", Seed::default());
    let local = settle(&mut w);
    assert!(!w.merge_shared(Some(&local), &[]).unwrap());
    let old = w.status().files.remove(0);
    assert!(old.current);
    let mut p = t.start("p", "peer", Seed::default());
    let peer = settle(&mut p);
    p.shutdown().unwrap();
    w.hold_until(Some(u64::MAX));
    assert!(w.merge_shared(Some(&peer), &[]).unwrap());
    assert!(!w.control().ready);
    assert!(!w.status().files[0].current);
    assert!(w.request(std::slice::from_ref(&old.file), 100).is_err());
    w.reconcile();
    until(|| {
        assert!(!w.merge_shared(Some(&peer), &[]).unwrap());
        ready(&mut w)
    });
    let hot = w.status().files.remove(0);
    assert_ne!(hot.key, old.key);
    assert!(!hot.current);
    assert_eq!(hot.known.as_ref().unwrap().key.as_ref(), Some(&old.key));
    assert!(!w.merge_shared(Some(&local), &[]).unwrap());
    assert!(w.control().ready);
    w.shutdown().unwrap();

    let mut seed = Seed {
        observed: Some(union(local, peer)),
        ..Seed::default()
    };
    seed.known.push((old.file, old.known.unwrap()));
    let mut restarted = t.start("w", "restart", seed);
    restarted.hold_until(Some(u64::MAX));
    until(|| ready(&mut restarted));
    let fresh = restarted.status().files.remove(0);
    assert_eq!(hot.key, fresh.key);
    assert!(!fresh.current);
    restarted.shutdown().unwrap();
}

fn next_result(w: &mut WorktreeEngine) -> u64 {
    until(|| {
        step(w);
        if let Some((token, write)) = w.pending() {
            if matches!(write, Write::Results(_)) {
                return true;
            }
            w.ack(token).unwrap();
        }
        false
    });
    w.pending().unwrap().0
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_startup_growth_during_flight_rejects_the_old_key() {
    let t = Scratch::new(true);
    // Already know everything the local run will report. Only startup growth
    // from the peer can change its key during this run.
    let mut training = t.start("w", "training", Seed::default());
    let local = settle(&mut training);
    let settled = training.status().files.remove(0);
    training.shutdown().unwrap();
    let startup = object! {"environmentObserved" => array![object! {
        "project" => settled.file.project, "paths" => array!["p.mjs"]
    }]};
    let mut w = t.start(
        "w",
        "running",
        Seed {
            observed: Some(local.clone()),
            ..Seed::default()
        },
    );
    until(|| ready(&mut w));
    assert_eq!(w.status().files[0].key, settled.key);
    step(&mut w);
    assert!(w.control().executing);
    assert!(w.merge_shared(Some(&startup), &[]).unwrap());
    assert!(!w.control().ready);
    w.hold_until(Some(u64::MAX));
    let token = next_result(&mut w);
    let new_key = w.status().files[0].key.clone();
    assert_ne!(new_key, settled.key);
    let report = w.learned().unwrap().clone();
    let later = object! {"environmentObserved" => array![object! {
        "project" => w.status().files[0].file.project.clone(), "paths" => array!["later"]
    }]};
    for _ in 0..2 {
        let (id, Write::Results(batch)) = w.pending().unwrap() else {
            panic!()
        };
        assert_eq!(id, token);
        assert_eq!(batch.end, End::Completed);
        let result = &batch.files[0];
        assert_eq!(result.key, settled.key);
        assert_eq!(result.decision, Decision::Stale);
        assert!(result.states.is_empty() && result.transitions.is_empty());
        assert_eq!(w.learned(), Some(&report));
        assert_eq!(
            w.merge_shared(Some(&later), &[]).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        step(&mut w);
    }
    w.ack(token).unwrap();
    assert!(w.status().files[0].known.is_none());
    assert!(!w.merge_shared(Some(&local), &[]).unwrap());
    assert!(!w.merge_shared(Some(&startup), &[]).unwrap());
    assert!(w.merge_shared(Some(&later), &[]).unwrap());
    assert!(!w.control().ready);
    w.hold_until(None);
    let retry = next_result(&mut w);
    let result = &w.pending_run().unwrap().batch.files[0];
    assert_eq!(result.decision, Decision::Accepted);
    assert_ne!(result.key, new_key);
    assert_eq!(result.key, w.status().files[0].key);
    w.ack(retry).unwrap();
    assert!(w.status().files[0].current);
    w.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn pending_inventory_is_immutable_and_globs_wake_quiet_without_runtime_reads() {
    let t = Scratch::new(false);
    let mut w = t.start("w", "first", Seed::default());
    w.hold_until(Some(u64::MAX));
    until(|| {
        step(&mut w);
        if let Some((token, write)) = w.pending() {
            if matches!(write, Write::Inventory(_)) {
                return true;
            }
            w.ack(token).unwrap();
        }
        false
    });
    let file = w.inventory_files().next().unwrap();
    let capture = |w: &WorktreeEngine| {
        let (id, Write::Inventory(index)) = w.pending().unwrap() else {
            panic!()
        };
        let key = index.get(w.ledger(), &file).unwrap();
        (
            id,
            key.key.clone(),
            key.closure_paths(w.ledger()).unwrap(),
            w.inventory_inputs().unwrap(),
        )
    };
    let held = capture(&w);
    let globs = [GlobListings {
        project: file.project.clone(),
        module: file.path.clone(),
        listings: vec!["./".into(), "assets/".into()],
    }];
    assert_eq!(
        w.merge_shared(None, &globs).unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
    step(&mut w);
    assert_eq!(capture(&w), held);
    assert!(w.inventory_globs().unwrap().is_empty());
    w.ack(held.0).unwrap();
    assert!(w.quiet().unwrap());
    assert!(w.merge_shared(None, &globs).unwrap());
    assert!(!w.control().ready);
    until(|| {
        assert!(!w.merge_shared(None, &globs).unwrap());
        step(&mut w);
        if let Some((token, write)) = w.pending() {
            if matches!(write, Write::Inventory(_)) {
                assert!(w.inventory_globs().unwrap().is_empty());
                let names = capture(&w).2;
                assert!(globs[0].listings.iter().all(|d| names.contains(d)));
            }
            w.ack(token).unwrap();
        }
        w.control().ready
    });
    let key = w.status().files.remove(0).key;
    assert_ne!(held.1, key);
    w.shutdown().unwrap();
    let mut restarted = t.start(
        "w",
        "restart",
        Seed {
            globs: globs.into(),
            ..Seed::default()
        },
    );
    until(|| ready(&mut restarted));
    assert_eq!(key, restarted.status().files[0].key);
    restarted.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn snapshot_merge_is_atomic_and_role_sensitive() {
    let t = Scratch::new(true);
    let mut w = t.start("w", "first", Seed::default());
    let reads = |modules: Value, recursive: Value| {
        object! {"observed" => array![object! {
            "testFile" => object! {"project" => "app", "path" => "a.test.mjs"},
            "paths" => array!["extra.mjs"], "modules" => modules,
            "directories" => array!["assets"], "recursive" => recursive
        }]}
    };
    let first = reads(array![], array![]);
    step(&mut w);
    let Some((token, Write::Revision(_))) = w.pending() else {
        panic!()
    };
    assert_eq!(
        w.merge_shared(Some(&first), &[]).unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
    assert!(w.ledger().paths().lookup(b"extra.mjs").is_none());
    w.ack(token).unwrap();
    let mut glob = GlobListings {
        project: "app".into(),
        module: "a.test.mjs".into(),
        listings: vec!["./".into(), "bad".into()],
    };
    assert!(
        w.merge_shared(Some(&first), std::slice::from_ref(&glob))
            .is_err()
    );
    // Neither the valid report nor the good marker before the bad one leaked.
    assert!(w.merge_shared(Some(&first), &[]).unwrap());
    glob.listings.pop();
    assert!(w.merge_shared(None, std::slice::from_ref(&glob)).unwrap());
    assert!(
        w.merge_shared(Some(&reads(array!["extra.mjs"], array![])), &[])
            .unwrap()
    );
    let full = reads(array!["extra.mjs"], array!["assets"]);
    assert!(w.merge_shared(Some(&full), &[]).unwrap());
    assert!(!w.merge_shared(Some(&full), &[glob.clone(), glob]).unwrap());
    assert!(!w.merge_shared(Some(&first), &[]).unwrap());
    w.shutdown().unwrap();
}
