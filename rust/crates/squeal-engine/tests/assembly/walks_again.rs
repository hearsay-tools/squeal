//! 032-696: a file that came or went makes every walk of a published listing
//! doubtful. An edit's own tests are then walked, keyed and run ahead of the
//! rest, and nothing of the rest is lost or run twice for it.
use super::edit_first::{edit, test};
use super::first_part::{Log, blocked, names, release, restart, set, stopped};
use super::*;
use squeal_engine::assembly::FileStatus;

#[path = "walks_again/asked.rs"]
mod asked;
#[path = "walks_again/elsewhere.rs"]
mod elsewhere;
#[path = "walks_again/long.rs"]
mod long;
#[path = "walks_again/raised.rs"]
mod raised;
#[path = "walks_again/returned.rs"]
mod returned;
#[path = "walks_again/steady.rs"]
mod steady;
#[path = "walks_again/switch.rs"]
mod switch;

/// Everything is listed, and nothing is due.
fn listed(name: &str) -> (Scratch, WorktreeEngine, Log) {
    listed_with(name, |_| ())
}
fn listed_with(name: &str, before: fn(&Scratch)) -> (Scratch, WorktreeEngine, Log) {
    listed_over(name, 3, before)
}
fn listed_over(name: &str, over: usize, before: fn(&Scratch)) -> (Scratch, WorktreeEngine, Log) {
    listed_as(name, (over, usize::MAX), before)
}
/// `whole_listing` and `long_listing`.
fn listed_as(
    name: &str,
    (over, long): (usize, usize),
    before: fn(&Scratch),
) -> (Scratch, WorktreeEngine, Log) {
    let (t, seed) = stopped(name, 0);
    t.write("package.json", r#"{"name":"x"}"#);
    t.write("old.mjs", "export default 1;");
    before(&t);
    let mut reg = t.reg();
    reg.incarnation = "restart".into();
    (reg.whole_listing, reg.long_listing) = (over, long);
    let mut e = WorktreeEngine::start(reg, seed, 0).unwrap();
    let mut log = Log::default();
    log.rest(&mut e);
    (t, e, Log::default())
}

fn remove(t: &Scratch, name: &str) {
    fs::remove_file(t.0.join("repo").join(name)).unwrap();
}

/// The keys of an engine that never saw another state of these files.
fn assert_as_fresh(t: &Scratch, e: WorktreeEngine) {
    let keys = |e: &WorktreeEngine| -> Vec<_> {
        let files = e.status().files;
        files.into_iter().map(|f| (f.file.path, f.key)).collect()
    };
    let mut have = keys(&e);
    have.sort();
    e.shutdown().unwrap();
    let mut e = restart(t, Seed::default());
    Log::default().rest(&mut e);
    let mut fresh = keys(&e);
    fresh.sort();
    assert_eq!(have, fresh);
    e.shutdown().unwrap();
}

/// What happens beside the edit, and its name.
type Beside = (&'static str, fn(&Scratch));
const CHANGES: [Beside; 6] = [
    ("document", |t| t.write("notes.md", "x")),
    ("source", |t| t.write("extra.mjs", "export default 1;")),
    ("deleted", |t| remove(t, "old.mjs")),
    ("renamed", |t| {
        fs::rename(t.0.join("repo/old.mjs"), t.0.join("repo/new.mjs")).unwrap()
    }),
    ("package", |t| {
        t.write("package.json", r#"{"name":"x","private":true}"#)
    }),
    ("settings", |t| {
        let old = fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();
        t.write("squeal.config.json", &(old + "\n"));
    }),
];

/// Edits a source beside this change. `over`: with fewer tests than that no
/// first part is made.
fn beside(name: &str, change: fn(&Scratch), paused: bool, over: usize) -> Log {
    let (t, mut e, mut log) = listed_over(&format!("{name}-{paused}-{over}"), over, |_| ());
    let known = |e: &WorktreeEngine| -> Vec<_> {
        let mut files = e.status().files;
        files.retain(|f| f.file.path != test(5));
        let known = |f: FileStatus| (f.file, f.known.map(|k| k.run.run_id));
        files.into_iter().map(known).collect()
    };
    let before = known(&e);
    if paused {
        assert!(e.quiet().unwrap());
    }
    change(&t);
    edit(&t, &mut e, "t05.mjs");
    if over < 14 {
        log.until(&mut e, |log, _| !log.runs.is_empty());
        assert_eq!(log.runs, [[test(5)]], "{name} {paused}");
        assert_eq!(log.first_parts(), [[test(5)]], "{name} {paused}");
        // The others are listed again too. Only these two are an input of each.
        let reached = if ["package", "settings"].contains(&name) {
            13
        } else {
            0
        };
        assert_eq!(e.status_view().reached(), reached, "{name} {paused}");
        assert!(log.lists.iter().all(|l| l.0), "{name}: {:?}", log.lists);
    }
    log.rest(&mut e);
    if log.ran().len() == 1 {
        assert_eq!(known(&e), before, "{name} {paused}");
    }
    assert_as_fresh(&t, e);
    log
}

fn own_test_first(paused: bool, changes: &[Beside]) {
    for &(name, change) in changes {
        let log = beside(name, change, paused, 3);
        let plain = beside(name, change, paused, 99);
        assert!(plain.first_parts().is_empty());
        // The same tests run, each as often, and one whole listing is enough.
        let runs = |log: &Log| {
            let mut runs = log.runs.concat();
            runs.sort();
            runs
        };
        assert_eq!(runs(&log), runs(&plain), "{name} {paused}");
        let whole = |log: &Log| log.lists.iter().filter(|l| !l.0).count();
        assert_eq!(whole(&log), whole(&plain), "{name} {paused}");
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edits_own_test_runs_before_the_rest_is_walked_again() {
    own_test_first(false, &CHANGES[..3]);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edits_own_test_runs_first_beside_a_rename_or_new_settings() {
    own_test_first(false, &CHANGES[3..]);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edits_own_test_runs_first_after_a_pause() {
    own_test_first(true, &CHANGES[..3]);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edits_own_test_runs_first_after_a_pause_with_a_rename_or_new_settings() {
    own_test_first(true, &CHANGES[3..]);
}

/// The tests that named the source before come first too, as many as a tier
/// has room for. The others wait for the rest, and each runs once.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_that_named_the_source_is_in_the_first_part() {
    let (t, mut e, mut log) = listed_with("readers", |t| {
        for n in [7, 8, 9] {
            t.write(
                &test(n),
                "import test from 'node:test';import './via.mjs';test('x',()=>{});",
            );
        }
        t.write("via.mjs", "import './shared.mjs';");
        t.write("shared.mjs", "export default 1;");
        t.write(
            &test(4),
            "import test from 'node:test';import './shared.mjs';test('x',()=>{});",
        );
    });
    t.write("notes.md", "x");
    edit(&t, &mut e, "shared.mjs");
    log.rest(&mut e);
    // The one that imports it itself, and the quickest of the others.
    let first = log.first_parts();
    assert_eq!((first.len(), first[0].len()), (1, 2));
    assert!(first[0].contains(&test(4)), "{first:?}");
    assert_eq!(log.ran(), names(&set([4, 7, 8, 9])));
    assert_eq!(log.runs.iter().flatten().count(), 4);
    assert_as_fresh(&t, e);
}

/// Only new bytes in one file, but most tests load it. Their walks are not
/// all asked for before the first of them runs (032-1076).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_that_most_tests_load_runs_its_own_test_first() {
    let run = |over: usize| {
        let (t, mut e, mut log) = listed_over(&format!("wide-{over}"), over, |t| {
            t.write("via.mjs", "import './t05.mjs';");
            for n in 7..12 {
                let text = "import test from 'node:test';import './via.mjs';test('x',()=>{});";
                t.write(&test(n), text);
            }
            t.write("late.js", "export default 1;");
        });
        t.write("t05.mjs", "import './late.js';export default 2;");
        e.reconcile();
        log.until(&mut e, |log, _| !log.runs.is_empty());
        if over == 3 {
            assert_eq!(log.lists.last().map(|l| l.0), Some(true), "{:?}", log.lists);
            assert!(log.runs[0].contains(&test(5)), "{:?}", log.runs);
            // Six load the file, and this part has some of them.
            let left = 6 - log.runs[0].len();
            assert!(left > 0);
            assert_eq!(e.status_view().reached(), left);
        }
        log.rest(&mut e);
        assert_eq!(e.status_view().reached(), 0);
        let wide = names(&set([5, 7, 8, 9, 10, 11])).len();
        assert_eq!(log.ran(), names(&set([5, 7, 8, 9, 10, 11])));
        assert_eq!(log.runs.iter().flatten().count(), wide, "{:?}", log.runs);
        // The walks that were put aside do not outlive the edit either.
        log.runs.clear();
        t.write("late.js", "export default 2;");
        e.reconcile();
        log.until(&mut e, |log, _| !log.runs.is_empty());
        log.rest(&mut e);
        assert_eq!(log.ran(), names(&set([5, 7, 8, 9, 10, 11])));
        assert_as_fresh(&t, e);
    };
    run(3);
    run(99);
}

/// An edit that few tests load needs few walks, so one listing is enough.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_that_few_tests_load_is_no_first_part() {
    let (t, mut e, mut log) = listed("narrow");
    edit(&t, &mut e, "t05.mjs");
    log.rest(&mut e);
    assert!(log.first_parts().is_empty());
    assert_eq!(log.runs, [[test(5)]]);
    assert_as_fresh(&t, e);
}

/// No test names what changed: one listing, as before.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_new_document_alone_is_no_first_part() {
    let (t, mut e, mut log) = listed("alone");
    t.write("notes.md", "x");
    e.reconcile();
    log.rest(&mut e);
    assert_eq!(log.lists.len(), 1);
    assert!(!log.lists[0].0 && log.runs.is_empty());
    assert_as_fresh(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_new_test_beside_an_edit_runs_first_with_it() {
    let (t, mut e, mut log) = listed("new-test");
    t.write(
        "new.test.mjs",
        "import test from 'node:test';import './t06.mjs';test('new',()=>{});",
    );
    edit(&t, &mut e, "t05.mjs");
    log.rest(&mut e);
    let first = ["new.test.mjs".to_owned(), test(5)];
    assert_eq!(log.first_parts(), [first.as_slice()]);
    assert_eq!(log.runs.iter().flatten().count(), 2);
    assert_eq!(e.status().files.len(), 15);
    assert_as_fresh(&t, e);
}

/// The first part has run, and the rest is being walked.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_during_the_long_read_gets_its_own_first_part() {
    let (t, mut e, mut log) = listed("second");
    t.write("notes.md", "x");
    edit(&t, &mut e, "t05.mjs");
    log.until(&mut e, |log, _| !log.runs.is_empty());
    log.until(&mut e, |_, e| e.discovered_closures() > 3);
    assert!(log.lists.iter().all(|l| l.0));
    edit(&t, &mut e, "t06.mjs");
    log.until(&mut e, |log, _| log.runs.len() == 2);
    assert_eq!(log.runs, [[test(5)], [test(6)]]);
    assert!(log.lists.iter().all(|l| l.0));
    log.rest(&mut e);
    assert_eq!(log.runs.len(), 2, "{:?}", log.runs);
    assert_as_fresh(&t, e);
}

/// An edited test that has not run yet waits beside the first part of a later
/// edit, whose settings move its key. It is still that edit's run (032-760).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edited_test_that_waits_beside_a_first_part_keeps_its_place() {
    let (t, mut e, mut log) = listed("waits");
    // Nothing starts: the machine is busy.
    let busy = |e: &mut WorktreeEngine| {
        e.step_with(0, 1000, |_| None, |_| {}).unwrap();
        if let Some((token, _)) = e.pending() {
            e.ack(token).unwrap();
        }
    };
    let phase = |e: &WorktreeEngine| {
        let files = e.status().files;
        files.iter().find(|f| f.file.path == test(6)).unwrap().phase
    };
    edit(&t, &mut e, "t06.mjs");
    until(|| {
        busy(&mut e);
        e.control().ready && phase(&e) == Some(Phase::Queued)
    });
    (CHANGES[4].1)(&t);
    edit(&t, &mut e, "t05.mjs");
    until(|| {
        busy(&mut e);
        e.partial_inventory()
    });
    assert_eq!(
        e.inventory_files().map(|f| f.path).collect::<Vec<_>>(),
        [test(5)]
    );
    let mut kinds = std::collections::BTreeMap::new();
    log.until(&mut e, |log, e| {
        for tier in e.active_tiers() {
            for f in e.status().files {
                if f.phase == Some(Phase::Running(tier.id)) {
                    kinds
                        .entry(f.file.path)
                        .or_insert((log.runs.len(), tier.kind));
                }
            }
        }
        kinds.contains_key(&test(6))
    });
    assert_eq!(kinds[&test(5)], (0, squeal_scheduler::Kind::Edit));
    assert_eq!(
        kinds[&test(6)],
        (1, squeal_scheduler::Kind::Edit),
        "{kinds:?}"
    );
    log.rest(&mut e);
    assert_as_fresh(&t, e);
}

/// It changes its own input with every run, so it rests (032-585). Its place
/// is neither lost in the first part nor taken as news after it, and a stop
/// meanwhile hands it over.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_that_rests_goes_on_resting() {
    for stop in [false, true] {
        let (t, mut e, mut log) = listed(&format!("resting-{stop}"));
        t.write(
            &test(13),
            "import test from 'node:test';import fs from 'node:fs';
test('x',()=>fs.writeFileSync('data.txt',String(process.hrtime.bigint())));",
        );
        e.reconcile();
        let own = |log: &Log| {
            let runs = log.runs.iter().flatten();
            runs.filter(|f| **f == test(13)).count()
        };
        log.until(&mut e, |log, _| own(log) == 3);
        log.rest(&mut e);
        let handed = e.handover();
        assert_eq!(handed.queued.len(), 1);
        t.write("notes.md", "x");
        if stop {
            blocked(&t, 5);
        }
        edit(&t, &mut e, "t05.mjs");
        if stop {
            log.until(&mut e, |_, _| t.0.join("tmp/started").exists());
            assert!(e.partial_inventory());
            assert_eq!(e.handover().queued, handed.queued);
            release(&t);
        }
        log.rest(&mut e);
        assert!(log.ran().contains(test(5).as_str()));
        assert_eq!(own(&log), 3, "{:?}", log.runs);
        let files = e.status().files;
        let file = files.iter().find(|f| f.file.path == test(13)).unwrap();
        assert_eq!(file.phase, Some(Phase::Unknown));
        e.shutdown().unwrap();
    }
}

/// Both tests run to their end, as often as without a first part.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_beside_an_open_run_loses_neither() {
    let runs = [3, 99].map(|over| {
        let name = format!("open-{over}");
        let (t, mut e, mut log) = listed_over(&name, over, |t| blocked(t, 6));
        edit(&t, &mut e, "t06.mjs");
        log.until(&mut e, |_, _| t.0.join("tmp/started").exists());
        t.write("notes.md", "x");
        edit(&t, &mut e, "t05.mjs");
        log.until(&mut e, |log, _| !log.runs.is_empty());
        assert_eq!(log.runs, [[test(5)]]);
        release(&t);
        log.rest(&mut e);
        assert_as_fresh(&t, e);
        log.runs
    });
    assert_eq!(runs[0], runs[1]);
}

/// Which Python made a result is noted beside its key. A first part does not
/// ask Pytest, and the note must still be there for the rest. The other test
/// has no result to trust, and rests until something of it moves.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_python_result_outlives_a_first_part() {
    let (t, mut e, mut log) = listed_with("python", |t| {
        python::python(t);
        t.write(
            "test_gone.py",
            "import os\ndef test_gone():\n    os._exit(3)\n",
        );
        t.write(
            "squeal.config.json",
            r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"pytest":[{"name":"py","include":["test_sample.py"],"python":".venv/bin/python"},{"name":"gone","include":["test_gone.py"],"python":".venv/bin/python"}],"env":{"allowlist":["PATH"]},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
        );
    });
    let python = |e: &WorktreeEngine| {
        let mut files = e.status().files;
        files.retain(|f| f.file.project != "app");
        let known = |f: FileStatus| (f.phase, f.current, f.known.map(|k| k.run.run_id));
        files.into_iter().map(known).collect::<Vec<_>>()
    };
    let before = python(&e);
    let ended = Some(Phase::Unknown);
    assert!(
        matches!(&before[..], [(_, true, Some(_)), (p, false, None)] if *p == ended),
        "{before:?}"
    );
    t.write("notes.md", "x");
    edit(&t, &mut e, "t05.mjs");
    log.rest(&mut e);
    assert_eq!(log.first_parts(), [[test(5)]]);
    assert!(!log.ran().contains("test_gone.py"), "{:?}", log.runs);
    assert_eq!(python(&e)[0], before[0], "{:?}", log.runs);
    e.shutdown().unwrap();
}
