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
    let files = e.status().files.into_iter().map(|f| f.file);
    let slow = |f: &TestFileRef| ["slow.test.mjs", "other.test.mjs"].contains(&f.path.as_str());
    let files: Vec<_> = files.filter(slow).collect();
    e.request_backlog(&files).unwrap();
    until(|| {
        pump(&mut e, now());
        e.active_tier().is_some() && t.0.join("entered").exists()
    });
    t.write("leaf.mjs", "export default 2;");
    // The first list after the edit, and what ran before the whole one.
    // The background rests for 20 s after a cut.
    let (mut lists, mut early, mut ran) = (vec![], vec![], vec![]);
    until_in(45, || {
        e.step(now(), 1_000 + now() as i64).unwrap();
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        if let Some((token, write)) = e.pending() {
            match write {
                Write::Inventory(_) => lists.push(e.partial_inventory()),
                Write::Results(batch) => {
                    let files = passed(batch).into_iter().map(str::to_owned);
                    ran.extend(files);
                    if !lists.contains(&false) {
                        early.clone_from(&ran);
                    }
                }
                Write::Revision(_) => (),
            }
            e.ack(token).unwrap();
        }
        let s = e.status();
        lists.contains(&false) && !s.running && s.files.iter().all(|f| f.current)
    });
    assert!(lists[0], "{lists:?}");
    assert!(early.contains(&"leaf.test.mjs".into()), "{early:?} {ran:?}");
    // What the cut run had finished is saved after that, and nothing is lost.
    let runs = |name: &str| ran.iter().filter(|f| *f == name).count();
    assert_eq!((runs("other.test.mjs"), runs("slow.test.mjs")), (1, 1));
    assert_eq!(runs("leaf.test.mjs"), 1);
    kept_walks::assert_true(&t, e);
}
