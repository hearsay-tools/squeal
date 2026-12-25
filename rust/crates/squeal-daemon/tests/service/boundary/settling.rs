//! 032-525: a saved result reaches a batch while another run settles. The
//! lane is scripted: it holds its next list until the test lets it go, so the
//! window between a run's last test and its acknowledgement stays open.
use super::*;

#[path = "settling_tree.rs"]
pub mod tree;
use tree::*;

#[test]
#[ignore = "requires paired Node executables"]
fn a_saved_change_is_told_once_while_another_run_settles() {
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "broken", "fail");
    t.window(&f, "b.test.mjs");
    told(t.batch(&f), FAILED, "a.test.mjs");
    t.silent(&f);
    t.release("testFiles");
    t.settled(&f, "b.test.mjs", "pass");
    t.silent(&f);

    t.edit(&f, "a.test.mjs", "repaired", "pass");
    t.window(&f, "c.test.mjs");
    told(t.batch(&f), FIXED, "a.test.mjs");
    t.silent(&f);
    t.release("testFiles");
    t.settled(&f, "c.test.mjs", "pass");
    t.silent(&f);
}

/// The disk is compared before the answer leaves, whoever changed it: an edit,
/// or the finished run itself.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_whose_inputs_moved_in_the_window_is_not_confirmed() {
    type Move = fn(&Path);
    let moves: [(&str, Move); 4] = [
        ("edited", |root| {
            fs::write(root.join("a.test.mjs"), format!("{PASS}// again")).unwrap()
        }),
        ("deleted", |root| {
            fs::remove_file(root.join("a.test.mjs")).unwrap()
        }),
        ("a new test file", |root| {
            fs::write(root.join("new.test.mjs"), PASS).unwrap()
        }),
        ("another configuration", |root| {
            let path = root.join("squeal.config.json");
            let text = fs::read_to_string(&path).unwrap();
            fs::write(path, text.replace("**/*.test.mjs", "**/[a-d].test.mjs")).unwrap()
        }),
    ];
    thread::scope(|scope| {
        for (what, change) in moves {
            scope.spawn(move || {
                let (f, t) = start(peer_config());
                t.edit(&f, "a.test.mjs", "broken", "fail");
                t.window(&f, "b.test.mjs");
                change(&t.root);
                eprintln!("{what}");
                for _ in 0..2 {
                    if what == "a new test file" {
                        t.unanswered(&f); // No input of the failure.
                    } else {
                        t.unconfirmed(&f);
                    }
                }
            });
        }
    });
}

/// The disk cannot show another runner environment. The lane names it before
/// the walks that follow, and from then on the old publication confirms nothing.
#[test]
#[ignore = "requires paired Node executables"]
fn a_lane_that_answers_differently_ends_the_window() {
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "broken", "fail");
    t.window(&f, "b.test.mjs");
    fs::write(t.home.join("resolved"), r#"{"another":true}"#).unwrap();
    t.hold("closure");
    t.release("testFiles");
    wait(|| t.held("closure") > 0);
    t.unanswered(&f);
}

/// What the finished run read before any test file is an input of every file.
#[test]
#[ignore = "requires paired Node executables"]
fn a_startup_input_the_run_found_ends_the_window() {
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "broken", "fail");
    fs::write(t.home.join("startup"), "tracked").unwrap();
    t.window(&f, "b.test.mjs");
    t.unanswered(&f);
}

/// Its old failure is untold, the run that just ended fixed it at the same key.
#[test]
#[ignore = "requires paired Node executables"]
fn the_old_failure_of_the_finished_run_itself_is_not_told() {
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "broken", "fail");
    fs::write(t.home.join("fails"), "").unwrap();
    t.hold("testFiles");
    let before = t.held("testFiles");
    t.force(&f, "a.test.mjs");
    wait(|| t.held("testFiles") > before);
    t.stands(&f);
    t.untold(&f);
    t.release("testFiles");
    t.settled(&f, "a.test.mjs", "pass");
    t.silent(&f);
}

/// Two worktrees with a lane each, both in the window at once.
#[test]
#[ignore = "requires paired Node executables"]
fn a_second_worktree_gets_its_own_news_only() {
    let (f, first) = start(peer_config());
    let second = first.second(&f);
    first.edit(&f, "a.test.mjs", "broken", "fail");
    second.request(&f, "b.test.mjs");
    second.settled(&f, "b.test.mjs", "pass");
    first.window(&f, "c.test.mjs");
    second.window(&f, "d.test.mjs");
    second.silent(&f);
    told(first.batch(&f), FAILED, "a.test.mjs");
    first.silent(&f);
    second.silent(&f);
    for (t, name) in [(&first, "c.test.mjs"), (&second, "d.test.mjs")] {
        t.release("testFiles");
        t.settled(&f, name, "pass");
        t.silent(&f);
    }
}
