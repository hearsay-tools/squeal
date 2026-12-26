//! A question about the results beside the runs that bring them.
use super::*;
use std::time::{Duration, Instant};

/// Questions that keep coming, as a shell loop or a status line asks them.
/// Each used to begin the listing again, and in a container, where a listing
/// takes a second, no run ever started.
fn questions_that_keep_coming(runner: Runner) {
    let two = Two::new(runner, pass(runner));
    let slow = two.repo.root.parent().unwrap().join("slow");
    fs::write(slow, "0.2").unwrap();
    let h = two.start(&two.repo.root);
    let by = Instant::now() + Duration::from_secs(15);
    let mut asked = 0;
    while two.runs(&two.repo.root) == 0 {
        assert!(
            Instant::now() < by,
            "{runner:?}: no run after {asked} questions"
        );
        let _ = h.refresh(true, Instant::now() + Duration::from_millis(200));
        asked += 1;
    }
    assert!(!failed(&current(&h, None)));
    end_all([h]);
}

#[test]
fn questions_that_keep_coming_leave_a_container_time_for_its_run() {
    questions_that_keep_coming(PytestInContainer);
}

#[test]
#[ignore = "requires paired Node executables"]
fn questions_that_keep_coming_leave_node_test_in_a_container_time_for_its_run() {
    questions_that_keep_coming(NodeInContainer);
}

/// `hooks_and_status_that_keep_coming_do_not_restart_a_listing` of
/// `publication.rs`, with one pytest file beside the files of node:test.
#[test]
#[ignore = "requires paired Node executables"]
fn questions_that_keep_coming_do_not_restart_the_listing_beside_pytest() {
    const FILES: usize = 400;
    let test = crate::registration::journal::PASS;
    let repo = Repo::live(test, false);
    for n in 0..FILES {
        fs::write(repo.root.join(format!("wide{n}.test.mjs")), test).unwrap();
    }
    let path = repo.root.join("squeal.config.json");
    let config = fs::read_to_string(&path).unwrap();
    python::python(&Scratch(repo.root.parent().unwrap().into()));
    let pytest =
        r#"{"pytest":[{"name":"py","include":["test_*.py"],"python":".venv/bin/python"}],"#;
    fs::write(path, config.replacen('{', pytest, 1)).unwrap();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let by = Instant::now() + Duration::from_secs(15);
    // The file of `Repo::live` and that of pytest are the other two.
    while !h.last().is_ok_and(|o| o.ready && o.files == FILES + 2) {
        assert!(Instant::now() < by, "never listed");
        let _ = h.refresh(false, Instant::now() + Duration::from_millis(15));
    }
    end_all([h]);
}
