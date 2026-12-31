//! 032-525: a saved result reaches a batch while another run settles. The
//! lane is scripted: it holds its next list until the test lets it go, so the
//! window between a run's last test and its acknowledgement stays open.
use super::*;

#[path = "settling_tree.rs"]
pub mod tree;
use tree::*;

#[path = "settling_kept.rs"]
mod kept;

// Only Linux says which program a host runs: elsewhere a status lists first.
#[cfg(target_os = "linux")]
#[path = "settling_rest.rs"]
mod rest;

#[path = "settling_status.rs"]
mod status;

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
                t.unconfirmed(&f);
                t.unconfirmed(&f);
            });
        }
    });
}

/// The disk cannot show another runner environment. The lane names it with the
/// list that it is asked for after a run, so before the walks that follow. From
/// then on the old publication confirms nothing.
#[test]
#[ignore = "requires paired Node executables"]
fn a_lane_that_answers_differently_ends_the_window() {
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "broken", "fail");
    let run = t.home.join("hold-run-b.test.mjs");
    fs::write(&run, "").unwrap();
    t.hold("testFiles");
    let before = t.held("testFiles");
    t.request(&f, "b.test.mjs");
    wait(|| t.calls("open b.test.mjs") > 0);
    fs::write(t.home.join("resolved"), r#"{"another":true}"#).unwrap();
    fs::remove_file(run).unwrap();
    wait(|| t.held("testFiles") > before);
    t.hold("closure");
    t.release("testFiles");
    wait(|| t.held("closure") > 0);
    t.unconfirmed(&f);
}

/// What the finished run read before any test file is an input of every file.
#[test]
#[ignore = "requires paired Node executables"]
fn a_startup_input_the_run_found_ends_the_window() {
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "broken", "fail");
    fs::write(t.home.join("startup"), "tracked").unwrap();
    t.window(&f, "b.test.mjs");
    t.unconfirmed(&f);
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

/// The same with a failure of another file, which that run does not touch.
#[test]
#[ignore = "requires paired Node executables"]
fn another_failure_is_told_beside_a_file_that_ran_again() {
    let (f, t) = start(peer_config());
    t.request(&f, "b.test.mjs");
    t.settled(&f, "b.test.mjs", "pass");
    t.silent(&f);
    t.edit(&f, "a.test.mjs", "broken", "fail");
    t.edit(&f, "b.test.mjs", "broken", "fail");
    fs::write(t.home.join("fails"), "").unwrap();
    t.hold("testFiles");
    let before = t.held("testFiles");
    t.force(&f, "a.test.mjs");
    wait(|| t.held("testFiles") > before);
    t.stands(&f);
    let text = told(t.batch(&f), FAILED, "b.test.mjs");
    assert!(!text.contains("[app] a.test.mjs"), "{text}");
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
    // Another content: the first one takes no result of it over (032-1085).
    fs::write(second.root.join("b.test.mjs"), format!("{PASS}// peer")).unwrap();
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

/// 032-716: that no test reads an edited file is no result to wait for. The hook
/// of the edit leaves it to the first one that the engine answers.
#[test]
#[ignore = "requires paired Node executables"]
fn a_file_that_no_test_reads_is_named_after_the_run_has_settled() {
    use crate::registration::AFTER_FRESH_SENT;
    let (f, t) = start(peer_config());
    let before = t.status(&f)["observation"]["revision"].as_i64();
    fs::write(t.root.join("other.mjs"), "export default 1;").unwrap();
    // The window must not hold the listing of this file.
    wait(|| {
        let o = &t.status(&f)["observation"];
        o["revision"].as_i64() > before && o["ready"].as_bool() == Some(true)
    });
    t.window(&f, "d.test.mjs");
    t.stands(&f);
    let asks = |edited| {
        AFTER_FRESH_SENT.set(Some(Box::new(|| ())));
        let mut hook = event(
            Harness::ClaudeCode,
            "main",
            None,
            Event::PostToolBatch { edited },
        );
        hook.session = t.session.as_str().into();
        let Reply::Answer { answer, report, .. } = t.hook(&f, &hook).unwrap() else {
            panic!("expected an answer")
        };
        if let Some(report) = report {
            t.accept(&f, &hook, report);
        }
        let text = match answer {
            Answer::Context(text) => text.as_str().map(str::to_owned),
            _ => None,
        };
        (AFTER_FRESH_SENT.take().is_none(), text)
    };
    for edited in [true, false] {
        assert_eq!(asks(edited), (false, None));
    }
    t.release("testFiles");
    t.settled(&f, "d.test.mjs", "pass");
    let (asked, text) = asks(false);
    assert!(asked && text.unwrap().contains("No result for other.mjs"));
    for _ in 0..2 {
        assert_eq!(asks(false), (false, None));
    }
}
