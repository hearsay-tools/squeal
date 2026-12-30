//! 032-1230: worktrees with the same content after a change share what the
//! change reaches, but for the first tests of the edit (011 C4 step 4).
use super::share_trees::{
    Runner::{Node, Vitest},
    Trees, trees,
};
use super::*;
use crate::engine::wait;

/// As `runner.tierSize`: what an edit without a namesake runs itself.
const OWN: usize = 4;
/// Two worktrees can still pick the last files at once.
const LATE: usize = 2;

/// The last file of the main worktree ends after `go`.
const BLOCK: &str = "while (here==='repo' && file===last && dep===1 && !existsSync('../go'))
  await setTimeout(20);";

#[test]
#[ignore = "requires paired Node executables"]
fn three_roots_share_what_a_source_reaches_through_others() {
    let t = trees(
        (Node, ""),
        "edit-three",
        (3, 12),
        "index",
        "await setTimeout(200);",
    );
    // No test reads it, so it is in no key and keeps nobody from a result.
    fs::write(t.roots[2].join("notes.txt"), "of this worktree").unwrap();
    let old = t.keys(&t.roots[0]);
    for root in &t.roots {
        t.change(root, 1);
    }
    for root in &t.roots {
        wait(|| t.moved_on(root, &old));
    }
    let keys = t.keys(&t.roots[0]);
    assert!(t.roots.iter().all(|root| t.keys(root) == keys));
    let starts = t.starts();
    let files: std::collections::HashSet<_> = starts.iter().map(|s| &s.1).collect();
    assert_eq!(files.len(), 12);
    assert!(starts.len() <= 3 * OWN + 12 - OWN + LATE, "{starts:?}");
    t.finish();
}

/// They are the edit's own tests, as in stable.
#[test]
#[ignore = "requires paired Node executables"]
fn direct_importers_of_a_source_without_a_namesake_do_not_wait() {
    let t = trees((Node, ""), "edit-direct", (2, 8), "dep", BLOCK);
    let old = t.keys(&t.roots[0]);
    t.change(&t.roots[0], 1);
    wait(|| t.started(&t.roots[0], 1) == 8);
    t.change(&t.roots[1], 1);
    // Some have ended there, and the usual lookup finds these.
    wait(|| t.moved_on(&t.roots[1], &old));
    assert!(t.started(&t.roots[1], 1) > 0);
    assert!(!t.moved_on(&t.roots[0], &old));
    t.go();
    wait(|| t.moved_on(&t.roots[0], &old));
    t.finish();
}

/// The main worktree is in its batch. The other one has the results saved so
/// far, ran the first tests of its edit, and waits for the rest. Says how many
/// it ran.
fn waiting(label: &str, body: &str) -> (Trees, Vec<Option<String>>, usize) {
    let body = format!("{BLOCK} {body}");
    let t = trees((Vitest, ""), label, (2, 12), "index", &body);
    let old = t.keys(&t.roots[0]);
    t.change(&t.roots[0], 1);
    wait(|| t.started(&t.roots[0], 1) == OWN);
    t.commit(&t.roots[0]);
    wait(|| t.started(&t.roots[0], 1) == t.files);
    t.change(&t.roots[1], 1);
    wait(|| t.started(&t.roots[1], 1) == OWN);
    t.commit(&t.roots[1]);
    let peer = format!("claim-wait:{}", id(&t.roots[1]));
    let by = end();
    loop {
        let said: Option<String> = t.h.repo.read(|tx| {
            tx.query_row("SELECT value FROM meta WHERE key=?", [&peer], |r| r.get(0))
                .optional()
        });
        let held = said.as_deref().and_then(|s| s.split_once(':'));
        let held = held.map_or(0, |(n, _)| n.parse().unwrap());
        let done = t.done(&t.roots[1]);
        if held > 0 && held + done == t.files {
            break;
        }
        assert!(Instant::now() < by, "{said:?} {done} {:?}", t.starts());
        std::thread::sleep(Duration::from_millis(20));
    }
    let ran = t.started(&t.roots[1], 1);
    (t, old, ran)
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_later_root_takes_the_results_of_a_batch_that_runs_elsewhere() {
    let (t, old, ran) = waiting("edit-later", "");
    t.go();
    wait(|| t.moved_on(&t.roots[1], &old));
    assert_eq!(t.started(&t.roots[1], 1), ran);
    t.finish();
}

/// What it waits for never comes: the owner has other keys now.
#[test]
#[ignore = "requires paired Node executables"]
fn a_change_of_the_owner_ends_the_wait() {
    let (t, old, ran) = waiting("edit-moved", "");
    let at = Instant::now();
    t.change(&t.roots[0], 2);
    wait(|| t.started(&t.roots[1], 1) > ran);
    eprintln!("runs {} ms after the change", at.elapsed().as_millis());
    wait(|| t.moved_on(&t.roots[1], &old));
    t.finish();
}

/// The owner edits one test again and again. The first edit cuts its batch, and
/// a fair turn runs the rest: here a file that does not end. That turn gives
/// way 30 s after it should have ended, and then the other root runs the file.
#[test]
#[ignore = "requires paired Node executables"]
fn an_owner_that_is_cut_again_and_again_starves_nobody() {
    let (t, old, _) = waiting("edit-cuts", "");
    let file = t.roots[0].join("0.test.mjs");
    let text = fs::read_to_string(&file).unwrap();
    let (mut edits, from) = (0, Instant::now());
    while !t.moved_on(&t.roots[1], &old) {
        edits += 1;
        fs::write(&file, format!("{text}// {edits}\n")).unwrap();
        assert!(from.elapsed() < Duration::from_secs(45), "{:?}", t.starts());
        std::thread::sleep(Duration::from_millis(400));
    }
    let ms = from.elapsed().as_millis();
    eprintln!("{edits} edits, {ms} ms until the other root had all results");
    t.go();
    wait(|| t.moved_on(&t.roots[0], &old));
    t.finish();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_stopped_owner_leaves_its_batch_to_the_other_root() {
    let (mut t, old, ran) = waiting("edit-stops", "");
    let owner = t.handles.remove(&t.roots[0]).unwrap();
    assert!(!retire(&owner).failed);
    drop(owner);
    wait(|| t.moved_on(&t.roots[1], &old));
    assert!(t.started(&t.roots[1], 1) > ran);
    t.finish();
}

/// 001-170: a failure elsewhere is run here before it counts.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_in_the_batch_of_another_root_is_run_here() {
    let fails = "if (here==='repo' && file===last) throw Error('there');";
    let (t, old, ran) = waiting("edit-fails", fails);
    t.go();
    wait(|| t.moved_on(&t.roots[1], &old));
    let status = t.handles[&t.roots[1]].status(true, end()).unwrap();
    for file in status.detail.unwrap().files {
        let known = file.known.unwrap();
        assert_eq!(format!("{:?}", known.states[0].outcome), "Pass");
    }
    assert!(t.started(&t.roots[1], 1) > ran);
    t.finish();
}

/// Each runs a part and waits for the part of the other.
#[test]
#[ignore = "requires paired Node executables"]
fn two_roots_with_small_batches_wait_for_each_other_and_end() {
    let small = r#""runner":{"backlogTierSize":2},"#;
    let body = "await setTimeout(150);";
    let t = trees((Node, small), "edit-crossed", (2, 16), "index", body);
    let old = t.keys(&t.roots[0]);
    for root in &t.roots {
        t.change(root, 1);
    }
    for root in &t.roots {
        wait(|| t.moved_on(root, &old));
    }
    let ran = [0, 1].map(|n| t.started(&t.roots[n], 1));
    assert!(ran.iter().all(|&n| n > OWN), "{ran:?}");
    // Each end of a small batch is another moment at which both can pick.
    assert!(ran[0] + ran[1] <= 2 * OWN + 16 - OWN + 2 * LATE, "{ran:?}");
    t.finish();
}
