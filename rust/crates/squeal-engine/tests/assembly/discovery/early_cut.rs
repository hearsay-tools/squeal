//! 032-1076. An edit cuts the background run as soon as the engine has seen
//! it. The new listing then has the session to itself, and no test of the run
//! writes into the worktree meanwhile and so ends the listing again and again.
use super::busy::{self, backlog, busy, now, outcome, starts};
use super::*;
use squeal_engine::outcomes::FileOutcome;
use squeal_store::repos::TestFileRef;

/// Whether the background run still goes on when the next list is published,
/// and how many sessions there were by then.
fn at_the_next_list(t: &Scratch, e: &mut WorktreeEngine) -> (bool, usize) {
    let mut seen = None;
    until(|| {
        e.step(now(), 1_000 + now() as i64).unwrap();
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        if let Some((token, write)) = e.pending() {
            if matches!(write, Write::Inventory(_)) {
                seen = Some((e.control().executing, starts(t).len()));
            }
            e.ack(token).unwrap();
        }
        seen.is_some()
    });
    seen.unwrap()
}

fn passed(batch: &ResultBatch) -> Vec<&str> {
    let files = batch.files.iter();
    let passed = files.filter(|f| f.decision == Decision::Accepted);
    passed.map(|f| f.file.path.as_str()).collect()
}

/// 032-1109. There is no saved run to say what the test read. Its static
/// import is enough to give way, not the declaration on its own.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_declared_input_cuts_early_only_when_imported() {
    for (path, imported) in [("unused.mjs", false), ("leaf.mjs", true)] {
        let t = Scratch::new(&format!("early-declared-{imported}"));
        t.write("unused.mjs", "export default 1;");
        let config = r#"{"coverage":{"enabled":false},"inputs":{"leaf.test.mjs":["leaf.mjs","unused.mjs"]}}"#;
        let mut e = busy::busy_with(&t, t.reg(), config);
        backlog(&t, &mut e);
        t.write(path, "export default 2;");
        let (executing, _) = at_the_next_list(&t, &mut e);
        assert_eq!(
            executing, !imported,
            "background still running at list: {path}"
        );
        if imported {
            let cut = outcome(&mut e);
            assert_eq!(cut.end, End::Cancelled);
            assert!(!passed(&cut).contains(&"leaf.test.mjs"));
            let next = outcome(&mut e);
            let leaf = next
                .files
                .iter()
                .find(|f| f.file.path == "leaf.test.mjs")
                .unwrap();
            assert_eq!(leaf.decision, Decision::Accepted);
            assert_eq!(leaf.states[0].outcome, Outcome::Fail);
        }
        fs::remove_file(t.0.join("gate")).unwrap();
        e.shutdown().unwrap();
    }
}

/// 032-1443. The slow test is declared to write the file, and its bytes are not in
/// its key. Nobody waits for work that follows from them.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_its_own_test_is_declared_to_write_cuts_no_run() {
    for created in [true, false] {
        let t = Scratch::new(&format!("early-written-{created}"));
        t.write("made", "1");
        let rule = format!(
            r#"{{"project":"","tests":["slow.test.mjs"],"paths":["made"],"createdByRun":{created}}}"#
        );
        let config = format!(r#"{{"coverage":{{"enabled":false}},"runtimeFiles":[{rule}]}}"#);
        let mut e = busy::busy_with(&t, t.reg(), &config);
        backlog(&t, &mut e);
        let before = e.control().revision;
        t.write("made", "2");
        let mut seen = None;
        until(|| {
            assert!(pump(&mut e, now()).is_none(), "the run ended");
            if seen.is_none() && e.control().revision > before {
                seen = Some(Instant::now());
            }
            seen.is_some_and(|at| at.elapsed() > Duration::from_millis(500))
        });
        fs::remove_file(t.0.join("gate")).unwrap();
        let run = outcome(&mut e);
        assert_eq!(run.end, End::Completed, "createdByRun {created}");
        assert!(passed(&run).contains(&"slow.test.mjs"), "{run:?}");
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_cuts_the_background_run_before_it_lists() {
    let t = Scratch::new("early-edit");
    let mut e = busy(&t, t.reg());
    let run = backlog(&t, &mut e);
    t.write("leaf.mjs", "export default 2;");
    assert_eq!(at_the_next_list(&t, &mut e), (false, 1));
    // What it had finished counts, but not at the bytes from before the edit.
    let cut = outcome(&mut e);
    assert_eq!(
        (cut.end, passed(&cut)),
        (End::Cancelled, vec!["other.test.mjs"])
    );
    let next = outcome(&mut e);
    assert!(t.0.join("gate").exists());
    let leaf = |f: &&FileOutcome| f.file.path == "leaf.test.mjs";
    let leaf = next.files.iter().find(leaf).unwrap();
    assert_eq!(leaf.decision, Decision::Accepted);
    assert_eq!(leaf.states[0].outcome, Outcome::Fail);
    assert_ne!(e.active_tier().map(|t| t.id), Some(run));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_test_cuts_the_background_run_when_it_is_listed() {
    let t = Scratch::new("early-new");
    let mut e = busy(&t, t.reg());
    // Its walk takes a while, so the cut run has ended before the next list.
    t.write(
        "vitest.config.mjs",
        "const load=id=>id.endsWith('new.test.mjs')?new Promise(r=>setTimeout(r,2000)):undefined;
export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:2},plugins:[{name:'slow',load}]};",
    );
    backlog(&t, &mut e);
    let new = "import {it} from 'vitest'; it('new',()=>{});";
    t.write("new.test.mjs", new);
    assert!(!at_the_next_list(&t, &mut e).0);
    let mut ran = vec![];
    until(|| {
        let batch = outcome(&mut e);
        ran.extend(passed(&batch).into_iter().map(str::to_owned));
        ran.contains(&"new.test.mjs".to_owned())
    });
    assert!(t.0.join("gate").exists(), "{ran:?}");
    e.shutdown().unwrap();
}

/// What the tests of the run itself make and remove is no edit.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn files_that_come_and_go_cut_nothing() {
    let t = Scratch::new("early-scratch");
    let mut e = busy(&t, t.reg());
    let run = backlog(&t, &mut e);
    for n in 0..4 {
        let name = format!("scratch{n}.txt");
        t.write(&name, "x");
        let after = e.control().revision;
        until(|| {
            pump(&mut e, now());
            e.control().revision > after
        });
        fs::remove_file(t.0.join("repo").join(name)).unwrap();
        assert_eq!(e.active_tier().map(|t| t.id), Some(run));
        assert!(e.control().executing);
    }
    fs::remove_file(t.0.join("gate")).unwrap();
    let batch = outcome(&mut e);
    assert_eq!((batch.end, passed(&batch).len()), (End::Completed, 3));
    e.shutdown().unwrap();
}

/// A checkout is no edit: the run goes on, as it does when that is published.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_checkout_of_many_files_does_not_cut_before_the_list() {
    let t = Scratch::new("early-checkout");
    let mut e = busy(&t, t.reg());
    let source = |n: usize, value: usize| {
        t.write(&format!("lib{n}.mjs"), &format!("export default {value};"));
    };
    (0..12).for_each(|n| source(n, 1));
    let reads: String = (0..12).map(|n| format!("import './lib{n}.mjs';")).collect();
    let test = format!("import {{it}} from 'vitest';{reads}it('leaf',()=>{{}});");
    t.write("leaf.test.mjs", &test);
    backlog(&t, &mut e);
    (0..12).for_each(|n| source(n, 2));
    assert!(at_the_next_list(&t, &mut e).0);
    fs::remove_file(t.0.join("gate")).unwrap();
    e.shutdown().unwrap();
}

/// What a test loads is as true as before a run that never finished it. So the
/// edit's own test does not wait for the walks of a whole cut group.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn only_the_files_that_a_cut_run_finished_are_walked_again() {
    let t = Scratch::new("early-walks");
    let mut e = start(&t);
    let gated = "import {it} from 'vitest';import {existsSync,writeFileSync} from 'node:fs';
it('b',{timeout:60000},async()=>{writeFileSync('../entered','');
while(existsSync('../gate')) await new Promise(r=>setTimeout(r,10));});";
    for i in 2..34 {
        t.write(&format!("b{i}.test.mjs"), gated);
    }
    t.write("m.mjs", "export default 1;");
    let own = "import {it} from 'vitest';import './m.mjs';it('own',()=>{});";
    t.write("b1.test.mjs", own);
    ready(&mut e);
    calls(&t);
    fs::write(t.0.join("gate"), "").unwrap();
    // `b0` ends, and the others wait for the gate.
    let files = e.status().files.into_iter().map(|f| f.file);
    let files: Vec<_> = files.filter(|f| f.path != "b1.test.mjs").collect();
    e.request_backlog(&files).unwrap();
    until(|| {
        pump(&mut e, now());
        t.0.join("entered").exists()
    });
    let before = e.status().revision;
    t.write("m.mjs", "export default 2;");
    busy::settle(&mut e, before);
    let calls = calls(&t);
    assert!(calls.contains(&"b1.test.mjs".into()), "{calls:?}");
    let quick = |c: &String| c == "b1.test.mjs" || c == "b0.test.mjs";
    assert!(calls.iter().all(quick), "{calls:?}");
    fs::remove_file(t.0.join("gate")).unwrap();
    kept_walks::assert_true(&t, e);
}

/// Many tests list a folder that git ignores, and others write into it all the
/// time. That ends no walk, so a small edit beside it is a small one, and what
/// the run that it cut had finished counts.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_tests_write_into_costs_a_cut_run_nothing() {
    let t = Scratch::new("early-folder");
    let mut e = many(
        &t,
        "import {readdirSync} from 'node:fs';readdirSync('shared/.tmp');",
    );
    fs::create_dir_all(t.0.join("repo/shared/.tmp")).unwrap();
    t.write("shared/.tmp/one", "1");
    settled(&mut e);
    gated_run(&t, &mut e);
    t.write("shared/.tmp/two", "2");
    t.write("leaf.mjs", "export default 2;");
    let seen = follow(&mut e);
    assert_eq!(seen.lists.first(), Some(&false), "{seen:?}");
    assert_eq!(seen.kept, ["other.test.mjs"], "{seen:?}");
    // The folder's names are in the keys of the seven, so these run again.
    assert_eq!(seen.ran.len(), 9, "{seen:?}");
    assert!(!seen.ran.contains(&"other.test.mjs".into()), "{seen:?}");
    e.shutdown().unwrap();
}

/// A file beside the edit that comes or goes can change where any import leads:
/// `./near` is another file now. So each test is walked again, and the edit's
/// own one goes first.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn after_a_cut_a_file_that_comes_is_a_wide_edit() {
    nearer_file(true);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn after_a_cut_a_file_that_goes_is_a_wide_edit() {
    nearer_file(false);
}
fn nearer_file(comes: bool) {
    let t = Scratch::new(&format!("early-near-{comes}"));
    t.write("near.js", "export default 1;");
    if !comes {
        t.write("near.mjs", "export default 1;");
    }
    let mut e = many(&t, "import './near';");
    settled(&mut e);
    gated_run(&t, &mut e);
    if comes {
        t.write("near.mjs", "export default 1;");
    } else {
        fs::remove_file(t.0.join("repo/near.mjs")).unwrap();
    }
    t.write("leaf.mjs", "export default 2;");
    let seen = follow(&mut e);
    assert_eq!(seen.lists.first(), Some(&true), "{seen:?}");
    assert!(seen.ran.contains(&"leaf.test.mjs".into()), "{seen:?}");
    // All that import it run at the file that the import means now.
    let many = seen.ran.iter().filter(|f| f.starts_with("many"));
    assert_eq!(many.count(), 7, "{seen:?}");
    kept_walks::assert_true(&t, e);
}

/// Seven tests with this code, where a first part needs more than five walks.
fn many(t: &Scratch, code: &str) -> WorktreeEngine {
    let mut reg = t.reg();
    reg.whole_listing = 5;
    let e = busy(t, reg);
    t.write(".gitignore", ".tmp\nnode_modules\n");
    for i in 0..7 {
        let text = format!("import {{it}} from 'vitest';{code}it('m',()=>{{}});");
        t.write(&format!("many{i}.test.mjs"), &text);
    }
    e
}

/// All but these two have a result, with what their runs have read in the keys.
fn settled(e: &mut WorktreeEngine) {
    busy::ready(e);
    let files = e.status().files.into_iter().map(|f| f.file);
    let files: Vec<_> = files.filter(|f| !gated(f)).collect();
    e.request_backlog(&files).unwrap();
    until_in(45, || {
        pump(e, now());
        let files = e.status().files;
        e.control().ready && files.iter().all(|f| f.current || gated(&f.file))
    });
}

fn gated(f: &TestFileRef) -> bool {
    ["slow.test.mjs", "other.test.mjs"].contains(&f.path.as_str())
}

/// These two run in the background: `other` has ended, and `slow` waits.
fn gated_run(t: &Scratch, e: &mut WorktreeEngine) {
    let files = e.status().files.into_iter().map(|f| f.file);
    let files: Vec<_> = files.filter(gated).collect();
    e.request_backlog(&files).unwrap();
    until(|| {
        pump(e, now());
        // Each has a worker of its own, so `slow` can begin before `other` ends.
        t.0.join("entered").exists() && e.tails().map(|(_, left)| left).eq([1])
    });
}

#[derive(Debug, Default)]
struct Seen {
    /// Whether each list is a first part.
    lists: Vec<bool>,
    /// What the cut run had finished and counts.
    kept: Vec<String>,
    /// What else ran, and what of this before the first whole list.
    ran: Vec<String>,
    early: Vec<String>,
}

/// What an edit brings, until every test has a result. The background rests
/// for 20 s after a cut.
fn follow(e: &mut WorktreeEngine) -> Seen {
    let mut seen = Seen::default();
    until_in(45, || {
        e.step(now(), 1_000 + now() as i64).unwrap();
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        if let Some((token, write)) = e.pending() {
            match write {
                Write::Inventory(_) => seen.lists.push(e.partial_inventory()),
                Write::Results(batch) => {
                    let files = passed(batch).into_iter().map(str::to_owned);
                    if batch.end == End::Cancelled {
                        seen.kept.extend(files);
                    } else {
                        seen.ran.extend(files);
                    }
                    if !seen.lists.contains(&false) {
                        seen.early.clone_from(&seen.ran);
                    }
                }
                Write::Revision(_) | Write::Kept(..) => (),
            }
            e.ack(token).unwrap();
        }
        let s = e.status();
        seen.lists.contains(&false) && !s.running && s.files.iter().all(|f| f.current)
    });
    seen.ran.sort();
    seen
}

/// Most tests load the edited file, and the run that it cut waits for its save.
/// The edit's own test does not wait for all the walks because of that.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn after_a_cut_a_widely_loaded_file_still_runs_its_own_test_first() {
    let t = Scratch::new("early-wide");
    let mut reg = t.reg();
    reg.whole_listing = 5;
    let mut e = busy(&t, reg);
    t.write("mid.mjs", "import './leaf.mjs';");
    // With the edit's own test two runs of an edit. More would wait for quiet.
    for i in 0..7 {
        let text = "import {it} from 'vitest';import './mid.mjs';it('w',()=>{});";
        t.write(&format!("wide{i}.test.mjs"), text);
    }
    busy::ready(&mut e);
    gated_run(&t, &mut e);
    t.write("leaf.mjs", "export default 2;");
    // The first list after the edit, and what ran before the whole one.
    let seen = follow(&mut e);
    assert!(seen.lists[0], "{seen:?}");
    assert!(seen.early.contains(&"leaf.test.mjs".into()), "{seen:?}");
    // What the cut run had finished is saved after that, and nothing is lost.
    assert_eq!(seen.kept, ["other.test.mjs"], "{seen:?}");
    let runs = |name: &str| seen.ran.iter().filter(|f| *f == name).count();
    assert_eq!((runs("other.test.mjs"), runs("slow.test.mjs")), (0, 1));
    assert_eq!(runs("leaf.test.mjs"), 1);
    kept_walks::assert_true(&t, e);
}
