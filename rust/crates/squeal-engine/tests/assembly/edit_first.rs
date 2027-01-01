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

pub(super) fn test(n: usize) -> String {
    format!("t{n:02}.test.mjs")
}

/// A stopped daemon's store, and `moved` sources that changed since. All files
/// but the last failed there, and a failed file goes before an edited one.
fn stopped(name: &str, moved: usize) -> (Scratch, Seed) {
    stopped_with(name, moved, "s")
}

/// The names of the sources start with `source`.
pub(super) fn stopped_with(name: &str, moved: usize, source: &str) -> (Scratch, Seed) {
    let t = Scratch::new(name);
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"inputs":{"t13.test.mjs":["data.txt"]},"coverage":{"enabled":false},"runner":{"tierSize":2}}"#,
    );
    t.write("data.txt", "1");
    for n in 0..FILES {
        t.write(&format!("{source}{n:02}.mjs"), "export default 1;");
        t.write(
            &test(n),
            &format!(
                "import test from 'node:test';import './{source}{n:02}.mjs';test('x',()=>{{}});"
            ),
        );
    }
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        e.status().ready
    });
    let mut seed = Seed {
        revision: e.ledger().number(),
        ..Seed::default()
    };
    note_rows(&e, &mut seed);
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
        seen_at: None,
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
        t.write(&format!("{source}{n:02}.mjs"), "export default 2;");
    }
    (t, seed)
}

/// The store holds the files as this engine saw them.
fn note_rows(e: &WorktreeEngine, seed: &mut Seed) {
    let ledger = e.ledger();
    let row = |id| {
        let name = ledger.paths().require(id).unwrap().to_vec();
        (name, ledger.record(id).unwrap().clone())
    };
    seed.rows = ledger.present().map(row).collect();
    seed.rows.sort_by(|a, b| b.0.cmp(&a.0));
}

/// Another daemon has seen the repository since, and each test that the store
/// knows passed at its key.
pub(super) fn passed(t: &Scratch, seed: &mut Seed) {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    let keys = e.status().files;
    note_rows(&e, seed);
    e.shutdown().unwrap();
    seed.known.retain_mut(|(file, known)| {
        let own = keys.iter().find(|f| f.file == *file);
        known.key = own.map(|f| f.key.clone());
        known.states[0].outcome = Outcome::Pass;
        own.is_some()
    });
}

fn restart(t: &Scratch, seed: Seed) -> WorktreeEngine {
    let mut reg = t.reg();
    reg.incarnation = "restart".into();
    WorktreeEngine::start(reg, seed, 0).unwrap()
}

/// The start's own revision is written, and nothing is listed yet.
pub(super) fn begun(e: &mut WorktreeEngine) {
    until(|| {
        pump(e, 0);
        e.ledger().head().is_some()
    });
    assert!(!e.status().ready);
}

pub(super) fn edit(t: &Scratch, e: &mut WorktreeEngine, name: &str) {
    let text = fs::read_to_string(t.0.join("repo").join(name)).unwrap();
    t.write(name, &format!("{text}\n// edited"));
    e.reconcile();
}

/// Adds the kind and the files of each tier that started since. Was there one?
fn new_tiers(
    e: &WorktreeEngine,
    seen: &mut BTreeSet<squeal_scheduler::RunId>,
    tiers: &mut Vec<(Kind, Vec<String>)>,
) -> bool {
    let (s, before) = (e.status(), tiers.len());
    for tier in e.active_tiers().filter(|tier| seen.insert(tier.id)) {
        let mine = |f: &&FileStatus| f.phase == Some(Phase::Running(tier.id));
        let files = s.files.iter().filter(mine).map(|f| f.file.path.clone());
        // With a permit the rest of an edit runs as the background does.
        let kind = if tier.many { Kind::Edit } else { tier.kind };
        tiers.push((kind, files.collect()));
    }
    tiers.len() > before
}

/// The same for each tier in the order they start, until all rest.
pub(super) fn tiers(e: &mut WorktreeEngine) -> Vec<(Kind, Vec<String>)> {
    let mut seen = BTreeSet::new();
    let mut tiers = vec![];
    until(|| {
        pump(e, 0);
        new_tiers(e, &mut seen, &mut tiers);
        let s = e.status();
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

/// 032-560: edits come faster than a round ends, so one always waits. What
/// changed before the start runs all the same, in the fifth tier at the latest.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn edits_that_never_stop_leave_a_turn_to_what_changed_earlier() {
    let (t, seed) = stopped("never", 1);
    let mut e = restart(&t, seed);
    begun(&mut e);
    // Slow enough for the next edits to be listed while it runs.
    let mut edits = 0;
    let mut edit = |e: &mut WorktreeEngine| {
        for _ in 0..4 {
            edits += 1;
            let slow = "new Promise(r=>setTimeout(r,300))";
            let text = format!("import test from 'node:test';test('{edits}',()=>{slow});");
            t.write(&test(1 + edits % (FILES - 1)), &text);
        }
        e.reconcile();
    };
    edit(&mut e);
    let (mut seen, mut tiers) = (BTreeSet::new(), vec![]);
    while !ran(&tiers).contains(&test(0)) {
        assert!(tiers.len() < 5, "{tiers:?}");
        until(|| {
            pump(&mut e, 0);
            new_tiers(&e, &mut seen, &mut tiers)
        });
        edit(&mut e);
    }
    assert_eq!(tiers.len(), 5, "the newer edits lead: {tiers:?}");
    e.shutdown().unwrap();
}

/// 032-560: a file names what it reads as an input, so an edit there is
/// catch-up. It still comes before the catch-up from before the start.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_file_far_from_a_new_edit_comes_before_what_changed_earlier() {
    let (t, seed) = stopped("far", 12);
    let mut e = restart(&t, seed);
    until(|| {
        pump(&mut e, 0);
        e.active_tier().is_some()
    });
    t.write("data.txt", "2");
    e.reconcile();
    let tiers = tiers(&mut e);
    let at = tiers.iter().position(|t| t.1.contains(&test(13))).unwrap();
    assert!(at <= 2, "{tiers:?}");
    assert_eq!(ran(&tiers), (0..12).chain([13]).map(test).collect());
    e.shutdown().unwrap();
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

/// Writes these sources at once, as a checkout does, and has them found by
/// one look.
fn move_sources(t: &Scratch, e: &mut WorktreeEngine, sources: std::ops::Range<usize>) {
    for n in sources {
        t.write(&format!("s{n:02}.mjs"), "export default 3;");
    }
    let before = e.ledger().number();
    e.reconcile();
    until(|| {
        pump(e, 0);
        e.ledger().number() == before + 1
    });
}
fn rested(name: &str) -> (Scratch, WorktreeEngine) {
    let (t, seed) = stopped(name, 0);
    let mut e = restart(&t, seed);
    tiers(&mut e);
    (t, e)
}

/// 032-734: a branch switch is no edit for a daemon that runs either (011-22).
/// Its files run in the background slots, several at once.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_revision_of_many_sources_is_no_edit() {
    for (moved, kind) in [(9, Kind::Edit), (10, Kind::Backlog)] {
        let (t, mut e) = rested(&format!("switch{moved}"));
        // No test reads these, so they do not count.
        (0..12).for_each(|n| t.write(&format!("note{n}.md"), "x"));
        move_sources(&t, &mut e, 0..moved);
        let tiers = tiers(&mut e);
        assert!(tiers.iter().all(|t| t.0 == kind), "{moved}: {tiers:?}");
        assert_eq!(ran(&tiers), (0..moved).map(test).collect(), "{moved}");
        e.shutdown().unwrap();
    }
}

/// Edits one after another do not add up to one, and a source that is edited
/// after the switch is an edit again.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_beside_a_revision_of_many_sources_stays_an_edit() {
    let (t, mut e) = rested("switch-two");
    move_sources(&t, &mut e, 0..6);
    move_sources(&t, &mut e, 6..12);
    let all = tiers(&mut e);
    assert!(all.iter().all(|t| t.0 == Kind::Edit), "{all:?}");
    e.shutdown().unwrap();

    for edited in [3, 13] {
        let (t, mut e) = rested(&format!("switch-edit{edited}"));
        move_sources(&t, &mut e, 0..12);
        edit(&t, &mut e, &format!("s{edited:02}.mjs"));
        let tiers = tiers(&mut e);
        let of = |n: usize| tiers.iter().rfind(|t| t.1.contains(&test(n))).unwrap().0;
        assert_eq!(of(edited), Kind::Edit, "{edited}: {tiers:?}");
        assert_eq!(of(0), Kind::Backlog, "{edited}: {tiers:?}");
        let all = (0..12).chain([edited]).map(test).collect();
        assert_eq!(ran(&tiers), all, "{edited}");
        e.shutdown().unwrap();
    }
}
