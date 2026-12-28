//! 032-1076. An edit cuts the background run as soon as the engine has seen
//! it. The new listing then has the session to itself, and no test of the run
//! writes into the worktree meanwhile and so ends the listing again and again.
use super::busy::{backlog, busy, now, outcome, starts};
use super::*;
use squeal_engine::outcomes::FileOutcome;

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
