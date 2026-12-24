//! 032-560: while nothing is listed yet, an edit's own tests are listed and
//! run ahead of the rest. To every reader that is a listing which goes on.
use super::edit_first::{begun, edit, stopped_with, test};
use super::*;
use squeal_engine::assembly::Standing;
use squeal_store::repos::TestFileRef;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

/// What an engine published and ran since its start, in order.
#[derive(Default)]
struct Log {
    /// Whether the inventory was a first part, and its files.
    lists: Vec<(bool, Vec<String>)>,
    runs: Vec<Vec<String>>,
    /// The engine's time goes on from here. It stands still without this.
    clock: Option<Instant>,
}
impl Log {
    fn step(&mut self, e: &mut WorktreeEngine) {
        let now = self.clock.map_or(0, failed_runner::clock);
        e.step(now, 1000 + now as i64).unwrap();
        if let Some((token, write)) = e.pending() {
            match write {
                Write::Inventory(_) => {
                    let mut files: Vec<_> = e.inventory_files().map(|f| f.path).collect();
                    files.sort();
                    self.lists.push((e.partial_inventory(), files));
                }
                Write::Results(r) => {
                    let files = r.files.iter().map(|f| f.file.path.clone());
                    self.runs.push(files.collect());
                }
                Write::Revision(_) => (),
            }
            e.ack(token).unwrap();
        }
        // No reader may take a first part for a listing that has ended.
        if e.partial_inventory() {
            let view = e.status_view();
            assert!(!view.control().ready && view.refining());
            assert_eq!(view.control().standing, Standing::No);
            assert_eq!(view.omitted(), None);
        }
    }
    #[track_caller]
    fn until(
        &mut self,
        e: &mut WorktreeEngine,
        mut done: impl FnMut(&Self, &WorktreeEngine) -> bool,
    ) {
        let start = Instant::now();
        until(|| {
            self.step(e);
            let ended = done(self, e);
            assert!(
                ended || start.elapsed() < Duration::from_secs(11),
                "still waiting: lists {:?}, runs {:?}, {:?}, failed {:?}",
                self.lists,
                self.runs,
                e.control(),
                e.failed_runners(),
            );
            ended
        });
    }
    /// Until every file is listed and nothing runs or waits.
    #[track_caller]
    fn rest(&mut self, e: &mut WorktreeEngine) {
        self.until(e, |_, e| {
            let s = e.status();
            s.ready && !s.running && s.files.iter().all(|f| f.phase != Some(Phase::Queued))
        });
    }
    fn ran(&self) -> BTreeSet<&str> {
        self.runs.iter().flatten().map(String::as_str).collect()
    }
    fn first_parts(&self) -> Vec<&[String]> {
        let parts = self.lists.iter().filter(|l| l.0);
        let mut parts: Vec<_> = parts.map(|l| l.1.as_slice()).collect();
        parts.dedup();
        parts
    }
}

fn set<const N: usize>(tests: [usize; N]) -> BTreeSet<String> {
    tests.map(test).into()
}
fn names(files: &BTreeSet<String>) -> BTreeSet<&str> {
    files.iter().map(String::as_str).collect()
}

/// Each source has the name of its test.
fn stopped(name: &str, moved: usize) -> (Scratch, Seed) {
    let (t, seed) = stopped_with(name, moved, "t");
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    (t, seed)
}

/// A runner with more than three test files is a long listing here.
fn restart(t: &Scratch, seed: Seed) -> WorktreeEngine {
    let mut reg = t.reg();
    reg.incarnation = "restart".into();
    reg.whole_listing = 3;
    WorktreeEngine::start(reg, seed, 0).unwrap()
}

/// This test runs until `release`.
fn blocked(t: &Scratch, n: usize) {
    let text =
        format!("import './t{n:02}.mjs';{BLOCK}").replace("import n from './n.mjs';", "const n=1;");
    t.write(&test(n), &text);
}
fn release(t: &Scratch) {
    fs::write(t.0.join("tmp/done"), "").unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edits_own_test_is_listed_and_run_before_the_rest() {
    for (name, file) in [("source", "t05.mjs"), ("itself", "t05.test.mjs")] {
        // The first source changed before the start.
        let (t, seed) = stopped(name, 1);
        // Another reader of the edited source, with a name of its own.
        t.write(
            &test(7),
            "import test from 'node:test';import './t05.mjs';test('x',()=>{});",
        );
        let mut e = restart(&t, seed);
        begun(&mut e);
        edit(&t, &mut e, file);
        let mut log = Log::default();
        log.until(&mut e, |log, _| !log.runs.is_empty());
        assert_eq!(log.runs, [[test(5)]]);
        assert_eq!(log.first_parts(), [[test(5)]]);
        assert!(log.lists.iter().all(|l| l.0), "{:?}", log.lists);
        log.rest(&mut e);
        // One whole listing is enough, and then every other test that is due
        // runs, as without a first part.
        assert_eq!(
            log.lists
                .iter()
                .filter(|l| !l.0)
                .map(|l| l.1.len())
                .collect::<Vec<_>>()[0],
            14
        );
        assert_eq!(
            log.runs.iter().flatten().filter(|f| **f == test(5)).count(),
            1
        );
        assert_eq!(log.ran(), names(&set([0, 5, 7])));
        // The others kept the results they had before the start.
        let mut files = e.status().files;
        files.retain(|f| f.known.is_none());
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].file.path, test(13));
        e.shutdown().unwrap();
    }
}

/// The walks from before the edit are kept for the rest, but not those that
/// reach the edited source.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_walk_from_before_the_edit_does_not_outlive_it() {
    let (t, _) = stopped("walked", 0);
    let reader = "import test from 'node:test';import './t05.mjs';test('x',()=>{});";
    t.write(&test(7), reader);
    t.write("late.js", "export default 1;");
    let mut e = restart(&t, Seed::default());
    let mut log = Log::default();
    log.until(&mut e, |_, e| e.discovered_closures() == 14);
    assert!(log.lists.is_empty());
    t.write("t05.mjs", "import './late.js';export default 2;");
    e.reconcile();
    log.rest(&mut e);
    assert_eq!(log.first_parts(), [[test(5)]]);
    log.runs.clear();
    t.write("late.js", "export default 2;");
    e.reconcile();
    log.until(&mut e, |log, _| !log.runs.is_empty());
    log.rest(&mut e);
    assert_eq!(log.ran(), names(&set([5, 7])));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_new_test_file_is_a_first_part() {
    let (t, seed) = stopped("added", 0);
    let mut e = restart(&t, seed);
    begun(&mut e);
    t.write(
        "new.test.mjs",
        "import test from 'node:test';test('new',()=>{});",
    );
    e.reconcile();
    let mut log = Log::default();
    log.rest(&mut e);
    assert_eq!(log.first_parts(), [["new.test.mjs"]]);
    assert_eq!(log.runs, [["new.test.mjs"]]);
    assert_eq!(e.status().files.len(), 15);
    e.shutdown().unwrap();
}

/// What the start itself found is an edit too, when no newer one came.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_change_from_before_the_start_is_a_first_part_of_its_own() {
    let (t, seed) = stopped("before", 1);
    let mut e = restart(&t, seed);
    let mut log = Log::default();
    log.rest(&mut e);
    assert_eq!(log.first_parts(), [[test(0)]]);
    assert_eq!(log.runs, [[test(0)]]);
    e.shutdown().unwrap();
}

/// No edit, an edit with more tests than a tier, one without any test, or a
/// repository that is listed at once.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn no_first_part_without_a_few_tests_of_a_long_listing() {
    type Case = (&'static str, usize, usize, &'static [&'static str]);
    let cases: [Case; 5] = [
        ("none", 3, 0, &[]),
        ("many", 3, 3, &[]),
        ("lone", 3, 0, &["data.txt"]),
        ("long", 14, 0, &["t05.mjs"]),
        ("short", 13, 0, &["t05.mjs"]),
    ];
    for (name, over, moved, edits) in cases {
        let (t, seed) = stopped(name, moved);
        let mut reg = t.reg();
        reg.incarnation = "restart".into();
        reg.whole_listing = over;
        let mut e = WorktreeEngine::start(reg, seed, 0).unwrap();
        begun(&mut e);
        edits.iter().for_each(|f| edit(&t, &mut e, f));
        let mut log = Log::default();
        log.rest(&mut e);
        assert_eq!(!log.first_parts().is_empty(), name == "short", "{name}");
        let due = match name {
            "none" => set([]),
            "many" => set([0, 1, 2]),
            "lone" => set([13]),
            _ => set([5]),
        };
        assert_eq!(log.ran(), names(&due), "{name}");
        e.shutdown().unwrap();
    }
}

/// Starts, edits a source and returns while its own test runs.
fn running(name: &str) -> (Scratch, WorktreeEngine, Log) {
    let (t, seed) = stopped(name, 0);
    blocked(&t, 5);
    let mut e = restart(&t, seed);
    begun(&mut e);
    edit(&t, &mut e, "t05.mjs");
    let mut log = Log::default();
    log.until(&mut e, |_, _| t.0.join("tmp/started").exists());
    assert!(e.partial_inventory());
    (t, e, log)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_while_the_first_part_runs_gets_its_own() {
    let (t, mut e, mut log) = running("meanwhile");
    edit(&t, &mut e, "t06.mjs");
    log.until(&mut e, |log, _| log.lists.len() > 1);
    release(&t);
    log.rest(&mut e);
    let parts = log.first_parts();
    assert_eq!(parts, [&[test(5)][..], &[test(5), test(6)][..]]);
    assert_eq!(log.ran(), names(&set([5, 6])));
    assert_eq!(e.status().files.len(), 14);
    e.shutdown().unwrap();
}

/// Its own files can be compared with the disk, for a hook, while everything
/// else is listed (032-584). To any other reader they are part of a listing.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_first_part_that_has_run_stands_until_a_file_of_it_moves() {
    for moves in [false, true] {
        let (t, mut e, mut log) = running(if moves { "moves" } else { "stands" });
        release(&t);
        // The run is judged, and the rest has not come yet.
        log.until(&mut e, |log, e| !log.runs.is_empty() && e.control().part);
        let current = |e: &WorktreeEngine| {
            let view = e.hook_view();
            let files = view.files().filter(|f| f.current);
            files.map(|f| f.path.to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(current(&e), [test(5)]);
        assert!(e.status().files.iter().all(|f| !f.current));
        if moves {
            t.write("t05.mjs", "export default 'moved';");
        }
        assert_eq!(e.confirm_inputs(1000).unwrap(), !moves);
        assert_eq!(e.control().part, !moves);
        assert_eq!(current(&e).is_empty(), moves);
        log.rest(&mut e);
        assert!(!e.control().part);
        assert_eq!(e.status().files.len(), 14);
        e.shutdown().unwrap();
    }
}

/// A file that the settings leave out on purpose is no gap in the listing
/// (032-583), so the first part stands beside it too.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_first_part_stands_where_the_settings_leave_a_file_out() {
    let t = Scratch::new("left-out");
    scratch::project(&t, "", &[], &[], "");
    for n in 0..5 {
        t.write(&test(n), "import {it} from 'vitest';it('x',()=>{});");
    }
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"vitest":{"exclude":["t04.test.mjs"]}}"#,
    );
    let mut e = restart(&t, Seed::default());
    begun(&mut e);
    edit(&t, &mut e, &test(1));
    let mut log = Log::default();
    log.until(&mut e, |log, e| !log.runs.is_empty() && e.control().part);
    assert_eq!(log.runs, [[test(1)]]);
    assert!(e.confirm_inputs(1000).unwrap());
    log.rest(&mut e);
    assert_eq!(log.first_parts(), [[test(1)]]);
    assert_eq!(e.status().files.len(), 5);
    assert_eq!(e.status_view().omitted(), Some(1));
    e.shutdown().unwrap();
}

/// Not only its result: the row itself must go with the whole listing.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_deleted_while_the_first_part_runs_is_gone_after_the_rest() {
    let (t, mut e, mut log) = running("deleted");
    fs::remove_file(t.0.join("repo").join(test(5))).unwrap();
    e.reconcile();
    release(&t);
    log.rest(&mut e);
    let s = e.status();
    assert_eq!(s.files.len(), 13);
    assert!(s.files.iter().all(|f| f.file.path != test(5)));
    e.shutdown().unwrap();
}

/// Many files move at once, as in a checkout of another branch.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_branch_switch_while_the_first_part_runs_is_judged_by_the_whole_listing() {
    let (t, mut e, mut log) = running("switch");
    for n in 0..4 {
        t.write(&format!("t{n:02}.mjs"), "export default 3;");
    }
    fs::remove_file(t.0.join("repo").join(test(9))).unwrap();
    e.reconcile();
    release(&t);
    log.rest(&mut e);
    assert_eq!(log.first_parts(), [[test(5)]]);
    assert_eq!(log.ran(), names(&set([0, 1, 2, 3, 5])));
    assert_eq!(e.status().files.len(), 13);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_lost_runner_ends_the_first_part_and_everything_is_listed() {
    let (t, mut e, mut log) = running("lost");
    release(&t);
    for pid in e.status().hosts {
        let kill = Command::new("/bin/kill")
            .args(["-KILL", &pid.to_string()])
            .status();
        assert!(kill.unwrap().success());
    }
    let mut now = 0;
    until(|| {
        now += 200;
        if let Some(r) = pump(&mut e, now) {
            log.runs
                .push(r.files.iter().map(|f| f.file.path.clone()).collect());
        }
        let s = e.status();
        s.ready && !s.running && s.files.len() == 14
    });
    assert!(log.ran().contains(test(5).as_str()));
    e.shutdown().unwrap();
}

/// Work that an earlier engine left is neither lost by a stop nor settled by
/// a first part that does not name it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn owed_work_survives_the_first_part() {
    let owed = TestFileRef::new("app", test(9));
    for stop in [true, false] {
        let (t, seed) = stopped(&format!("owed{stop}"), 0);
        blocked(&t, 5);
        let mut e = restart(&t, seed);
        e.owe([owed.clone()]);
        begun(&mut e);
        edit(&t, &mut e, "t05.mjs");
        let mut log = Log::default();
        log.until(&mut e, |_, _| t.0.join("tmp/started").exists());
        assert_eq!(e.handover().inherited, std::slice::from_ref(&owed));
        release(&t);
        if !stop {
            log.rest(&mut e);
            assert_eq!(log.ran(), names(&set([5, 9])));
            assert_eq!(e.handover(), Default::default());
        }
        e.shutdown().unwrap();
    }
}

/// Another worktree's results are looked up for each file once.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_rest_still_asks_for_another_worktrees_results() {
    let (t, mut seed) = stopped("peers", 0);
    seed.known.clear();
    let mut e = restart(&t, seed);
    let asked = Arc::new(Mutex::new(vec![]));
    let seen = asked.clone();
    e.dormant_results(move |files| {
        let files = files.iter().map(|(f, _)| f.path.clone());
        seen.lock().unwrap().push(files.collect::<Vec<_>>());
        Ok(Default::default())
    });
    begun(&mut e);
    edit(&t, &mut e, "t05.mjs");
    let mut log = Log::default();
    log.rest(&mut e);
    let asked = asked.lock().unwrap();
    assert_eq!(asked[0], [test(5)]);
    let rest: Vec<_> = (0..14).filter(|n| *n != 5).map(test).collect();
    assert_eq!(asked.last().unwrap(), &rest);
    e.shutdown().unwrap();
}

/// It changes its own input with every run. Neither the whole listing nor a
/// first part of another edit is news to it, so both let it rest (032-585).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_that_rests_after_its_first_part_is_not_woken_by_the_rest() {
    for case in ["before", "after", "another"] {
        let (t, seed) = stopped(&format!("rests-{case}"), 0);
        let mut e = (case != "before").then(|| restart(&t, seed.clone()));
        if let Some(e) = &mut e {
            begun(e);
        }
        t.write(
            &test(13),
            "import test from 'node:test';import fs from 'node:fs';
test('x',()=>fs.writeFileSync('data.txt',String(process.hrtime.bigint())));",
        );
        let mut e = e.unwrap_or_else(|| restart(&t, seed));
        e.reconcile();
        let mut log = Log::default();
        let own = |log: &Log| {
            log.runs
                .iter()
                .flatten()
                .filter(|f| **f == test(13))
                .count()
        };
        log.until(&mut e, |log, _| own(log) == 3);
        assert_eq!(log.first_parts()[0], [test(13)]);
        if case == "another" {
            edit(&t, &mut e, "t05.mjs");
            log.until(&mut e, |log, _| log.ran().contains(test(5).as_str()));
        }
        log.rest(&mut e);
        assert_eq!(e.status().files.len(), 14);
        assert_eq!(own(&log), 3, "{case}: {:?}", log.runs);
        let files = e.status().files;
        let file = files.iter().find(|f| f.file.path == test(13)).unwrap();
        assert_eq!(file.phase, Some(Phase::Unknown));
        // An edit of it starts anew.
        edit(&t, &mut e, &test(13));
        log.until(&mut e, |log, _| own(log) == 4);
        e.shutdown().unwrap();
    }
}

/// The same path again is a new edit, also when a first part has had it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn edits_during_every_run_of_a_first_part_never_make_its_test_rest() {
    let (t, mut e, mut log) = running("again");
    for _ in 0..4 {
        fs::remove_file(t.0.join("tmp/started")).unwrap();
        edit(&t, &mut e, "t05.mjs");
        log.until(&mut e, |_, _| t.0.join("tmp/started").exists());
    }
    release(&t);
    log.rest(&mut e);
    let files = e.status().files;
    let file = files.iter().find(|f| f.file.path == test(5)).unwrap();
    assert!(file.current, "{file:?}");
    e.shutdown().unwrap();
}

/// The short one is listed at once, but its tests wait for the rest.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn of_several_runners_only_the_edited_test_is_a_first_part() {
    let (t, seed) = stopped("several", 0);
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"few","include":["*.few.mjs"]},{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"runner":{"tierSize":2}}"#,
    );
    for n in ["a", "b"] {
        t.write(
            &format!("{n}.few.mjs"),
            "import test from 'node:test';test('x',()=>{});",
        );
    }
    let mut e = restart(&t, seed);
    begun(&mut e);
    edit(&t, &mut e, "t05.mjs");
    let mut log = Log::default();
    log.rest(&mut e);
    assert_eq!(log.first_parts(), [[test(5)]]);
    assert_eq!(log.runs[0], [test(5)]);
    assert_eq!(e.status().files.len(), 16);
    e.shutdown().unwrap();
}

/// Pytest cannot list some of its tests, so it is not asked before the rest.
#[test]
#[ignore = "requires SQUEAL_NODE and pytest"]
fn a_native_runner_is_not_asked_for_a_first_part() {
    use std::os::unix::fs::PermissionsExt;
    let (t, seed) = stopped("native", 0);
    python::python(&t);
    // It tells when it is asked.
    let bin = t.0.join("repo/.venv/bin");
    fs::rename(bin.join("python"), bin.join("asked-python")).unwrap();
    let asked = t.0.join("asked");
    let script = format!(
        "#!/bin/sh\necho >> '{}'\nexec '{}' \"$@\"\n",
        asked.display(),
        bin.join("asked-python").display()
    );
    fs::write(bin.join("python"), script).unwrap();
    fs::set_permissions(bin.join("python"), fs::Permissions::from_mode(0o755)).unwrap();
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"pytest":[{"name":"py","include":["test_sample.py"],"python":".venv/bin/python"}],"env":{"allowlist":["PATH"]},"coverage":{"enabled":false}}"#,
    );
    let mut e = restart(&t, seed);
    begun(&mut e);
    edit(&t, &mut e, "t05.mjs");
    let mut log = Log::default();
    log.until(&mut e, |log, _| !log.runs.is_empty());
    assert_eq!(log.runs, [[test(5)]]);
    assert!(!asked.exists());
    log.rest(&mut e);
    assert!(asked.exists());
    assert_eq!(e.status().files.len(), 15);
    e.shutdown().unwrap();
}

/// Each runner has few enough tests of the edit, but not both together.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_tests_of_all_runners_count_for_a_first_part() {
    for (size, first) in [(1, false), (2, true)] {
        let (t, seed) = stopped(&format!("both{size}"), 0);
        t.write(
            "squeal.config.json",
            &format!(
                r#"{{"nodeTest":[{{"name":"app","include":["*.test.mjs"]}},{{"name":"spec","include":["*.spec.mjs"]}}],"coverage":{{"enabled":false}},"runner":{{"tierSize":{size}}}}}"#
            ),
        );
        for n in 4..8 {
            t.write(
                &format!("t{n:02}.spec.mjs"),
                &format!("import test from 'node:test';import './t{n:02}.mjs';test('x',()=>{{}});"),
            );
        }
        let mut e = restart(&t, seed);
        begun(&mut e);
        edit(&t, &mut e, "t05.mjs");
        let mut log = Log::default();
        log.rest(&mut e);
        assert_eq!(!log.first_parts().is_empty(), first);
        assert_eq!(e.status().files.len(), 18);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_runner_that_comes_back_beside_a_first_part_is_listed_with_the_rest() {
    let t = failed_runner::mixed("repaired");
    for n in 0..5 {
        t.write(&format!("t{n:02}.mjs"), "export default 1;");
        t.write(&test(n), "import test from 'node:test';test('x',()=>{});");
    }
    blocked(&t, 3);
    let mut e = restart(&t, Seed::default());
    // Vitest writes into `node_modules` when it starts. A look at the folder
    // in that moment is made again later, by the engine's clock.
    let mut log = Log {
        clock: Some(Instant::now()),
        ..Log::default()
    };
    begun(&mut e);
    edit(&t, &mut e, "t03.mjs");
    log.until(&mut e, |_, _| t.0.join("tmp/started").exists());
    assert_eq!(e.failed_runners().len(), 1);
    failed_runner::install(&t);
    e.retry_failed();
    for _ in 0..150 {
        log.step(&mut e);
        std::thread::sleep(Duration::from_millis(4));
    }
    assert_eq!(log.first_parts(), [[test(3)]]);
    release(&t);
    log.until(&mut e, |_, e| {
        let c = e.control();
        c.ready && !c.running && !c.retrying && e.failed_runners().is_empty()
    });
    assert_eq!(e.status().files.len(), 7);
    let own = log.runs.iter().flatten().filter(|f| **f == test(3));
    assert_eq!(own.count(), 1);
    e.shutdown().unwrap();
}
