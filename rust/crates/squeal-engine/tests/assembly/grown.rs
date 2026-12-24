//! 032-566. A run that read more than its key named is kept, once, under the
//! key that names it all, if what it read more stood unchanged since before it.
use super::scratch::{paused, start};
use super::*;

const LOOK: &str = "if(fs.existsSync('nope.json'))throw Error('there');";

/// Every result until nothing runs and nothing waits.
fn runs(e: &mut WorktreeEngine) -> Vec<ResultBatch> {
    runs_at(e, 0)
}

/// `speed` milliseconds of the engine's clock for each real one.
pub(super) fn runs_at(e: &mut WorktreeEngine, speed: u64) -> Vec<ResultBatch> {
    let mut seen = vec![];
    let start = std::time::Instant::now();
    until(|| {
        seen.extend(pump(e, start.elapsed().as_millis() as u64 * speed));
        let s = e.status();
        assert!(s.problem.is_none(), "{s:?}");
        let rests = |f: &squeal_engine::assembly::FileStatus| {
            matches!(f.phase, Some(Phase::Settled | Phase::Unknown))
        };
        !seen.is_empty() && s.ready && !s.running && s.files.iter().all(rests)
    });
    seen
}

fn decisions(batches: &[ResultBatch]) -> Vec<Decision> {
    batches.iter().map(|b| b.files[0].decision).collect()
}

/// One run, kept, and current. Gives the key it is kept under.
fn once(e: &mut WorktreeEngine) -> String {
    let seen = runs(e);
    assert_eq!(decisions(&seen), [Decision::Accepted]);
    let file = &e.status().files[0];
    assert!(file.current);
    let key = seen[0].files[0].key.clone();
    assert_eq!(file.known.as_ref().unwrap().key.as_ref(), Some(&key));
    key
}

/// The first run is refused. `during` happens while the test pauses.
fn again(t: &Scratch, e: &mut WorktreeEngine, during: impl FnOnce()) {
    t.write("../gate", "");
    paused(t, e);
    during();
    fs::remove_file(t.0.join("gate")).unwrap();
    // An edit of a running test is followed by a wait of 20 s.
    let seen = decisions(&runs_at(e, 20));
    assert_ne!(seen[0], Decision::Accepted, "{seen:?}");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_tracked_file_read_for_the_first_time_needs_no_second_run() {
    let t = Scratch::new("grown-file");
    let mut e = start(&t, "", &["data.txt"], &[], "read('data.txt','old');");
    let key = once(&mut e);
    // It is an input now, so its next bytes are another key.
    t.write("data.txt", "new");
    e.reconcile();
    let seen = runs(&mut e);
    assert_ne!(seen[0].files[0].key, key);
    let state = &e.status().files[0].known.as_ref().unwrap().states[0].clone();
    assert_eq!(state.outcome, Outcome::Fail);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_was_absent_all_along_needs_no_second_run() {
    let t = Scratch::new("grown-absent");
    let body = "if(fs.existsSync('sub/nope.json')||fs.existsSync('no/dir/f'))throw Error('there');";
    let mut e = start(&t, "", &["sub/f"], &[], body);
    let key = once(&mut e);
    t.write("sub/nope.json", "");
    e.reconcile();
    assert_ne!(runs(&mut e)[0].files[0].key, key);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_failure_that_read_something_new_is_told_once() {
    let t = Scratch::new("grown-fail");
    let mut e = start(&t, "", &["data.txt"], &[], "read('data.txt','other');");
    let seen = runs(&mut e);
    assert_eq!(decisions(&seen), [Decision::Accepted]);
    let told = seen[0].files[0].transitions.iter().map(|t| t.to);
    assert!(told.clone().all(|to| to == Outcome::Fail) && told.count() > 0);
    e.shutdown().unwrap();
}

/// Review 001 wave 12d, B1: the pass of a run that saw no file must not be
/// kept under the key that has the file.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_appears_after_the_look_runs_again() {
    let t = Scratch::new("grown-late");
    let mut e = start(&t, "", &[], &[], &format!("{LOOK}await pause();"));
    again(&t, &mut e, || t.write("nope.json", ""));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_came_and_went_during_the_run_runs_again() {
    let t = Scratch::new("grown-flash");
    let mut e = start(&t, "", &[], &[], &format!("{LOOK}await pause();"));
    again(&t, &mut e, || {
        t.write("nope.json", "");
        fs::remove_file(t.0.join("repo/nope.json")).unwrap();
    });
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_the_run_runs_again_also_when_it_is_taken_back() {
    for back in [false, true] {
        let t = Scratch::new(if back { "grown-back" } else { "grown-edit" });
        let body = "fs.readFileSync('data.txt');await pause();";
        let mut e = start(&t, "", &["data.txt"], &[], body);
        again(&t, &mut e, || {
            t.write("data.txt", "new");
            if back {
                t.write("data.txt", "old");
            }
        });
        e.shutdown().unwrap();
    }
}

/// Git says nothing about it, so nobody knows its bytes from before the run.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_file_read_for_the_first_time_runs_again() {
    let t = Scratch::new("grown-ignored");
    let mut e = start(&t, "secret\n", &[], &["secret"], "read('secret','old');");
    assert_eq!(
        decisions(&runs(&mut e)),
        [Decision::Stale, Decision::Accepted]
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_listed_for_the_first_time_needs_no_second_run() {
    let t = Scratch::new("grown-folder");
    let body = "if(fs.readdirSync('dir').join()!=='f,sub'||
fs.readdirSync('dir',{recursive:true}).length!==3||fs.readdirSync('.').length<4)throw Error('names');";
    let mut e = start(&t, "", &["dir/f", "dir/sub/g"], &[], body);
    let key = once(&mut e);
    // Its names are in the key now.
    t.write("dir/sub/h", "");
    e.reconcile();
    let seen = runs(&mut e);
    assert_ne!(seen[0].files[0].key, key);
    let state = &e.status().files[0].known.as_ref().unwrap().states[0].clone();
    assert_eq!(state.outcome, Outcome::Fail);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_listed_folder_that_got_a_name_during_the_run_runs_again() {
    for back in [false, true] {
        let name = if back {
            "grown-dirback"
        } else {
            "grown-diredit"
        };
        let t = Scratch::new(name);
        let body = "fs.readdirSync('dir');await pause();";
        let mut e = start(&t, "", &["dir/f"], &[], body);
        again(&t, &mut e, || {
            t.write("dir/new", "");
            if back {
                fs::remove_file(t.0.join("repo/dir/new")).unwrap();
            }
        });
        e.shutdown().unwrap();
    }
}
