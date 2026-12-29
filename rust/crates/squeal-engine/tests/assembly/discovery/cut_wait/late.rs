//! 032-1110. The whole inventory was published while the cut was still
//! active. Its listing cannot judge the run. Which files get the next one?
use super::*;

const LEAF: &str = "leaf.test.mjs";
const OTHER: &str = "other.test.mjs";

/// A real background run. `request_backlog` would be a broad checkpoint,
/// not the automatic baseline an edit can put aside.
fn background(t: &Scratch, count: usize, prepare: impl FnOnce(&Scratch)) -> WorktreeEngine {
    let mut reg = wrapped(t);
    reg.long_listing = 0;
    let config = format!(
        r#"{{"runner":{{"backlogTierSize":{count}}},
        "baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
    );
    let mut e = busy::busy_with(t, reg, &config);
    prepare(t);
    // Two files: OTHER stays queued. Three: the flight includes it too.
    e.clone_times(|files| {
        let time = |f: &squeal_store::repos::TestFileRef| match f.path.as_str() {
            LEAF | "slow.test.mjs" => 1,
            OTHER => 2,
            _ => 3,
        };
        Ok(files.iter().map(|f| (f.clone(), time(f))).collect())
    });
    busy::ready(&mut e);
    until(|| {
        pump(&mut e, now());
        t.0.join("entered").exists()
    });
    assert_eq!(e.active_tier().unwrap().files.len(), count);
    listed_beside(t, &mut e);
    e
}

fn held(t: &Scratch, prepare: impl FnOnce(&Scratch)) -> WorktreeEngine {
    let mut e = background(t, 3, prepare);
    edit(t, &mut e, "leaf.mjs", "export default 2;");
    assert_eq!(lists(&mut e, |e| e.control().ready), 1);
    assert!(!e.partial_inventory() && e.control().executing);
    e
}

fn release(t: &Scratch) {
    fs::remove_file(t.0.join("held-end")).unwrap();
}

/// The edit's result, not a result of the run that was cut.
fn first(e: &mut WorktreeEngine, name: &str, want: Outcome) {
    let batch = busy::outcome(e);
    assert!(e.partial_inventory(), "the cut was saved before the edit");
    assert_eq!(batch.files.len(), 1);
    let f = &batch.files[0];
    assert_eq!(f.file.path, name);
    assert_eq!(f.decision, Decision::Accepted);
    assert_eq!(f.states[0].outcome, want);
}

fn finish(t: &Scratch, mut e: WorktreeEngine) {
    fs::remove_file(t.0.join("gate")).unwrap();
    until_in(35, || {
        pump(&mut e, now());
        e.control().ready && !e.control().running && !e.partial_inventory()
    });
    kept_walks::assert_true(t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_late_cut_still_gives_the_edit_its_first_part() {
    let t = Scratch::new("late-cut");
    let mut e = held(&t, |_| ());
    release(&t);
    first(&mut e, LEAF, Outcome::Fail);
    finish(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn another_edit_goes_first_and_the_earlier_one_still_runs() {
    let t = Scratch::new("late-other");
    let mut e = held(&t, |_| ());
    edit(
        &t,
        &mut e,
        OTHER,
        "import {it} from 'vitest';it('new',()=>{});",
    );
    release(&t);
    first(&mut e, OTHER, Outcome::Pass);
    until_in(35, || {
        pump(&mut e, now());
        !e.partial_inventory() && file(&e, LEAF).current
    });
    let leaf = file(&e, LEAF).known.unwrap();
    assert_eq!(leaf.states[0].outcome, Outcome::Fail);
    finish(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_second_save_of_the_same_file_wins() {
    let t = Scratch::new("late-again");
    let mut e = held(&t, |_| ());
    edit(&t, &mut e, "leaf.mjs", "export default 1; // fixed");
    release(&t);
    first(&mut e, LEAF, Outcome::Pass);
    finish(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_picked_file_that_went_away_is_not_run() {
    for rename in [false, true] {
        let t = Scratch::new("late-gone");
        let mut e = held(&t, |_| ());
        let rev = e.control().revision;
        let path = t.0.join("repo").join(LEAF);
        if rename {
            fs::rename(path, t.0.join("repo/new.test.mjs")).unwrap();
        } else {
            fs::remove_file(path).unwrap();
        }
        lists(&mut e, |e| e.control().revision > rev);
        release(&t);
        until_in(35, || {
            if let Some(b) = pump(&mut e, now()) {
                assert!(
                    !b.files
                        .iter()
                        .any(|f| f.file.path == LEAF && f.decision == Decision::Accepted)
                );
            }
            e.control().ready && !e.control().running && !e.partial_inventory()
        });
        assert!(e.status().files.iter().all(|f| f.file.path != LEAF));
        if rename {
            let new = file(&e, "new.test.mjs").known.unwrap();
            assert_eq!(new.states[0].outcome, Outcome::Fail);
        }
        finish(&t, e);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_branch_switch_is_not_a_reason_to_force_a_pick() {
    for reads in [false, true] {
        let t = Scratch::new("late-switch");
        let mut e = held(&t, |t| {
            hint_cut::branch(t);
            if reads {
                // The first edit alone passes. The switch breaks the test.
                t.write(
                    LEAF,
                    "import {it,expect} from 'vitest';import n from './leaf.mjs';\
                     import x from './near.js';it('leaf',()=>expect(n+x).toBe(3));",
                );
            }
        });
        let rev = e.control().revision;
        crate::scratch::git(&t, &["switch", "broken"]);
        lists(&mut e, |e| e.control().revision > rev);
        release(&t);
        until_in(35, || {
            pump(&mut e, now());
            // An unrelated switch must not replay the earlier pick. A
            // change to an import can earn a fresh one in its own right.
            if !reads {
                assert!(!e.partial_inventory());
            }
            e.control().ready && file(&e, LEAF).current
        });
        assert_eq!(
            file(&e, LEAF).known.unwrap().states[0].outcome,
            Outcome::Fail
        );
        finish(&t, e);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_first_part_does_not_forget_the_rest_of_a_wide_edit() {
    let t = Scratch::new("late-wide");
    let mut e = held(&t, |t| {
        for i in 0..8 {
            t.write(
                &format!("reader{i}.test.mjs"),
                "import {it} from 'vitest';import './leaf.mjs';it('reads',()=>{});",
            );
        }
    });
    release(&t);
    let batch = busy::outcome(&mut e);
    assert!(e.partial_inventory() && batch.files.len() < 9);
    // Release the two-minute quiet wait of the remaining readers, without
    // enqueuing any of them. They must already be in the queue.
    e.commit_moment();
    until_in(35, || {
        pump(&mut e, now());
        let files = e.status().files;
        let readers = files.iter().filter(|f| f.file.path.starts_with("reader"));
        e.control().ready && readers.filter(|f| f.current).count() == 8 && file(&e, LEAF).current
    });
    finish(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_stop_drains_the_cut_and_a_restart_has_no_pick() {
    let t = Scratch::new("late-stop");
    let mut e = held(&t, |_| ());
    e.stop_runs().unwrap();
    release(&t);
    until(|| {
        pump(&mut e, now());
        assert!(!e.partial_inventory());
        !e.has_unsaved_runs()
    });
    e.shutdown().unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    busy::ready(&mut e);
    assert!(!e.partial_inventory() && !file(&e, LEAF).current);
    finish(&t, e);
}

#[path = "waiter.rs"]
mod waiter;
