//! 032-560. A start with a used store finds everything that changed since the
//! daemon ran last. An edit made after that start comes before all of it, and
//! all of it still runs.
use super::*;
use squeal_engine::assembly::FileStatus;
use squeal_engine::outcomes::{Check, Known, Provenance, State};
use squeal_scheduler::Kind;
use std::collections::BTreeSet;

/// Test files that a source of their own can change.
const FILES: usize = 14;

fn test(n: usize) -> String {
    format!("t{n:02}.test.mjs")
}

/// A stopped daemon's store, and `moved` sources that changed since. All files
/// but the last failed there, and a failed file goes before an edited one.
fn stopped(name: &str, moved: usize) -> (Scratch, Seed) {
    let t = Scratch::new(name);
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"runner":{"tierSize":2}}"#,
    );
    for n in 0..FILES {
        t.write(&format!("s{n:02}.mjs"), "export default 1;");
        t.write(
            &test(n),
            &format!("import test from 'node:test';import './s{n:02}.mjs';test('x',()=>{{}});"),
        );
    }
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        e.status().ready
    });
    let ledger = e.ledger();
    let mut seed = Seed {
        revision: ledger.number(),
        ..Seed::default()
    };
    let row = |id| {
        let name = ledger.paths().require(id).unwrap().to_vec();
        (name, ledger.record(id).unwrap().clone())
    };
    seed.rows = ledger.present().map(row).collect();
    seed.rows.sort_by(|a, b| b.0.cmp(&a.0));
    let failed = Known {
        key: None,
        run: Provenance {
            worktree: e.worktree().into(),
            run_id: "old-1".into(),
            revision: seed.revision,
            commit: None,
            dirty: false,
        },
        recorded_at: 0,
        remote: None,
        states: vec![State {
            check: Check::File,
            outcome: Outcome::Fail,
            duration_ms: None,
            location: None,
            summary: None,
            fingerprint: None,
        }],
    };
    let files = e
        .status()
        .files
        .into_iter()
        .filter(|f| f.file.path != test(FILES - 1));
    seed.known = files.map(|f| (f.file, failed.clone())).collect();
    e.shutdown().unwrap();
    for n in 0..moved {
        t.write(&format!("s{n:02}.mjs"), "export default 2;");
    }
    (t, seed)
}

fn restart(t: &Scratch, seed: Seed) -> WorktreeEngine {
    let mut reg = t.reg();
    reg.incarnation = "restart".into();
    WorktreeEngine::start(reg, seed, 0).unwrap()
}

/// The start's own revision is written, and nothing is listed yet.
fn begun(e: &mut WorktreeEngine) {
    until(|| {
        pump(e, 0);
        e.ledger().head().is_some()
    });
    assert!(!e.status().ready);
}

fn edit(t: &Scratch, e: &mut WorktreeEngine, name: &str) {
    let text = fs::read_to_string(t.0.join("repo").join(name)).unwrap();
    t.write(name, &format!("{text}\n// edited"));
    e.reconcile();
}

/// The kind and the files of each tier in the order they start, until all rest.
fn tiers(e: &mut WorktreeEngine) -> Vec<(Kind, Vec<String>)> {
    let mut seen = BTreeSet::new();
    let mut tiers = vec![];
    until(|| {
        pump(e, 0);
        let s = e.status();
        for tier in e.active_tiers().filter(|tier| seen.insert(tier.id)) {
            let mine = |f: &&FileStatus| f.phase == Some(Phase::Running(tier.id));
            let files = s.files.iter().filter(mine).map(|f| f.file.path.clone());
            tiers.push((tier.kind, files.collect()));
        }
        s.ready && !s.running && s.files.iter().all(|f| f.phase != Some(Phase::Queued))
    });
    tiers
}

fn ran(tiers: &[(Kind, Vec<String>)]) -> BTreeSet<String> {
    tiers.iter().flat_map(|t| t.1.iter().cloned()).collect()
}

/// The stable counts a start's changes from 10 as catch-up. Below it they are
/// an edit's work too, but older than the one that was just made.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_during_the_first_listing_comes_before_what_changed_earlier() {
    for moved in [1, 3, 9, 10, 12] {
        let (t, seed) = stopped(&format!("early{moved}"), moved);
        let mut e = restart(&t, seed);
        begun(&mut e);
        edit(&t, &mut e, &test(13));
        let tiers = tiers(&mut e);
        assert!(tiers[0].1.contains(&test(13)), "{moved}: {tiers:?}");
        let all = (0..moved).chain([13]).map(test).collect();
        assert_eq!(ran(&tiers), all, "{moved}");
        e.shutdown().unwrap();
    }
}

/// Nothing was edited since: the few files are an edit's work, as before.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_changed_before_a_start_runs_without_an_edit() {
    for (moved, kind) in [(9, Kind::Edit), (10, Kind::Backlog)] {
        let (t, seed) = stopped(&format!("alone{moved}"), moved);
        // No test reads these, so they do not count.
        (0..12).for_each(|n| t.write(&format!("note{n}.md"), "x"));
        let mut e = restart(&t, seed);
        let tiers = tiers(&mut e);
        assert!(tiers.iter().all(|t| t.0 == kind), "{tiers:?}");
        assert_eq!(ran(&tiers), (0..moved).map(test).collect(), "{moved}");
        e.shutdown().unwrap();
    }
}

/// The start's work is queued, and a part of it runs.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_after_the_first_listing_comes_before_what_still_waits() {
    for moved in [9, 12] {
        let (t, seed) = stopped(&format!("late{moved}"), moved);
        let mut e = restart(&t, seed);
        until(|| {
            pump(&mut e, 0);
            e.active_tier().is_some()
        });
        edit(&t, &mut e, &test(13));
        let tiers = tiers(&mut e);
        let at = tiers.iter().position(|t| t.1.contains(&test(13))).unwrap();
        // One tier ran, and one can run beside it.
        assert!(at <= 2, "{moved}: {tiers:?}");
        assert_eq!(ran(&tiers), (0..moved).chain([13]).map(test).collect());
        e.shutdown().unwrap();
    }
}

/// An edit reaches a file that the start had reached already.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_file_that_changed_before_and_after_the_start_is_an_edit() {
    let (t, seed) = stopped("both", 12);
    let mut e = restart(&t, seed);
    begun(&mut e);
    edit(&t, &mut e, "s11.mjs");
    let tiers = tiers(&mut e);
    assert_eq!(tiers[0].0, Kind::Edit);
    assert!(tiers[0].1.contains(&test(11)), "{tiers:?}");
    assert_eq!(ran(&tiers), (0..12).map(test).collect());
    e.shutdown().unwrap();
}
