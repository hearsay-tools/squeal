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
    // The next question can start another listing before we sample `ready`.
    // The first publication stays recorded. Count Repo::live's file and pytest too.
    while h.telemetry().0["firstPublicationMs"].as_i64().is_none()
        || !h.last().is_ok_and(|o| o.files == FILES + 2)
    {
        assert!(Instant::now() < by, "never listed");
        let _ = h.refresh(false, Instant::now() + Duration::from_millis(15));
    }
    end_all([h]);
}

/// A pytest project in a slow container, and the folder with its switches.
fn slow(more: &[&str]) -> (Two, PathBuf) {
    let both = |t: &Scratch| {
        for file in more {
            t.write(file, pass(PytestInContainer));
        }
    };
    let two = Two::with(PytestInContainer, pass(PytestInContainer), both, |_| {});
    let home = two.repo.root.parent().unwrap().to_owned();
    fs::write(home.join("slow"), "0.5").unwrap();
    (two, home)
}

/// What Docker ran inside, a line for each.
fn calls(home: &Path) -> Vec<String> {
    let log = fs::read_to_string(home.join("calls")).unwrap_or_default();
    log.lines().map(str::to_owned).collect()
}

/// Begins a listing and returns while it is under way.
fn list_again(two: &Two, home: &Path) {
    fs::write(home.join("calls"), "").unwrap();
    fs::write(two.repo.root.join("later.txt"), "").unwrap();
    wait(|| !calls(home).is_empty());
}

/// The image is new after the listing under way has read it, and before the
/// question. Only a listing that begins later can know.
#[test]
fn a_listing_under_way_does_not_answer_a_later_question() {
    let (two, home) = slow(&[]);
    let h = two.start(&two.repo.root);
    let before = current(&h, None);
    list_again(&two, &home);
    fs::write(home.join("rebuilt"), "").unwrap();
    let seen = h.refresh(true, end()).unwrap();
    let file = seen.detail.unwrap().files.pop().unwrap();
    assert!(seen.observation.ready);
    assert_ne!(Some(&file.key), before.key.as_ref());
    let of_now = |k: Known| k.key.as_ref() == Some(&file.key);
    assert!(!file.current || file.known.is_some_and(of_now));
    end_all([h]);
}

#[test]
fn questions_at_once_share_a_listing() {
    let (two, home) = slow(&[]);
    let h = two.start(&two.repo.root);
    current(&h, None);
    list_again(&two, &home);
    std::thread::scope(|s| {
        let ask = || h.refresh(true, end()).map(|r| r.observation.ready);
        let all: Vec<_> = (0..12).map(|_| s.spawn(ask)).collect();
        for one in all {
            assert!(one.join().unwrap().unwrap());
        }
    });
    // The one under way and that of the questions.
    assert_eq!(calls(&home), ["listing "; 2]);
    end_all([h]);
}

/// The edited file runs before those that never ran, beside questions too.
#[test]
fn an_edit_during_a_listing_beside_questions_goes_first() {
    let (two, home) = slow(&["test_a.py", "test_b.py", "test_c.py"]);
    let h = two.start(&two.repo.root);
    wait(|| !calls(&home).is_empty());
    two.write(&two.repo.root, fail(PytestInContainer));
    let by = Instant::now() + Duration::from_secs(20);
    let first = loop {
        assert!(Instant::now() < by, "{:?}", calls(&home));
        let _ = h.refresh(true, Instant::now() + Duration::from_millis(200));
        if let Some(run) = calls(&home).into_iter().find(|c| c.starts_with("run")) {
            break run;
        }
    };
    assert!(first.contains("test_x.py"), "{first}");
    assert!(!first.contains("test_a.py"), "{first}");
    end_all([h]);
}

/// At its deadline, also behind one that may wait longer, or as soon as the
/// listing cannot succeed.
#[test]
fn a_question_does_not_wait_without_end() {
    let (two, home) = slow(&[]);
    let h = two.start(&two.repo.root);
    current(&h, None);
    fs::write(home.join("slow"), "4").unwrap();
    list_again(&two, &home);
    let ask = &|by| h.refresh(true, by);
    std::thread::scope(|s| {
        let patient = s.spawn(move || ask(end()));
        std::thread::sleep(Duration::from_millis(100));
        let began = Instant::now();
        let hasty = |_| s.spawn(move || ask(began + Duration::from_secs(1)));
        for one in (0..3).map(hasty).collect::<Vec<_>>() {
            let error = one.join().unwrap().unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        }
        assert!(began.elapsed() < Duration::from_secs(2));
        assert!(patient.join().unwrap().unwrap().observation.ready);
    });
    fs::write(home.join("slow"), "0.1").unwrap();
    fs::write(home.join("broken"), "").unwrap();
    let began = Instant::now();
    let seen = h.projected_refresh(false, end()).unwrap().observation;
    assert!(!seen.ready && seen.failed_runners == 1, "{seen:?}");
    assert!(began.elapsed() < Duration::from_secs(9));
    end_all([h]);
}
