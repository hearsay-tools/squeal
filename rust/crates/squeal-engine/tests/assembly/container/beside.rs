//! Runs beside each other in one container (032-982).
use super::kept::{calls, count, forget, js_with};
use super::*;
use crate::lanes::{FAIL, PASS, Watched, file, hold, ran, release};
use std::collections::BTreeSet;

const FILES: [&str; 2] = ["test_a.py", "test_b.py"];

/// Each file imports `m.py`, says that it runs with that value and in which
/// slot, and goes on once `hold-<name>` is gone. It fails at 0.
fn pytest(t: &Scratch, settings: &str) -> Watched {
    let reg = fixture(t);
    t.write(
        "squeal.config.json",
        &format!(
            r#"{{"pytest":[{{"name":"py","include":["test_[ab].py"],"python":".venv/bin/python","container":"backend","batchSize":1{settings}}}],"containers":{{"backend":{{"image":"demo","keyMode":"image-id"}}}},"baseline":{{"onStart":"lookup-then-run-missing"}},"env":{{"allowlist":["PATH"]}}}}"#
        ),
    );
    t.write("m.py", "V = 1\n");
    let top = t.0.to_str().unwrap();
    for name in ["a", "b"] {
        t.write(
            &format!("test_{name}.py"),
            &format!(
                "import os, time, m\ndef test_it():\n    slot = os.environ['SQUEAL_SLOT']\n\
                 \x20   with open('{top}/ran', 'a') as f: f.write(f'{name}{{m.V}} {{slot}}\\n')\n\
                 \x20   end = time.time() + 15\n\
                 \x20   while os.path.exists('{top}/hold-{name}'):\n\
                 \x20       assert time.time() < end\n        time.sleep(.01)\n\
                 \x20   assert m.V\n"
            ),
        );
    }
    allow(t, true);
    Watched::new(WorktreeEngine::start(reg, Seed::default(), 0).unwrap())
}
/// Both files at once, in a slot each.
fn both(t: &Scratch, w: &mut Watched, value: u8) {
    w.until("both", |_| ran(t).len() == 2);
    let ran = ran(t);
    let part = |n: usize| ran.iter().map(move |r| r.split(' ').nth(n).unwrap());
    assert_eq!(
        part(0).map(str::to_owned).collect::<BTreeSet<_>>(),
        [format!("a{value}"), format!("b{value}")].into()
    );
    assert_eq!(part(1).collect::<BTreeSet<_>>(), ["1", "2"].into());
    fs::remove_file(t.0.join("ran")).unwrap();
}

#[test]
fn pytest_files_run_at_once_in_the_first_pass_and_after_an_edit() {
    let t = Scratch::new("beside-pytest");
    hold(&t, &["a", "b"]);
    let mut w = pytest(&t, "");
    both(&t, &mut w, 1);
    assert!(w.batches.is_empty());
    release(&t, "a");
    release(&t, "b");
    w.settled();
    // One edit of what both import, in one run of two batches.
    hold(&t, &["a", "b"]);
    forget(&t);
    t.write("m.py", "V = 0\n");
    both(&t, &mut w, 0);
    assert_eq!(w.e.active_tiers().count(), 1);
    release(&t, "a");
    release(&t, "b");
    w.settled();
    for file in FILES {
        assert_eq!(w.said(file), [PASS, FAIL], "{file}");
    }
    assert_eq!(count(&t, "run") + count(&t, "rm"), 0, "{:?}", calls(&t));
    w.e.shutdown().unwrap();
}

/// The graph and the digest of the packages are those of slot 1.
#[test]
fn a_python_environment_of_a_slot_has_one_run_at_a_time() {
    let t = Scratch::new("beside-slot");
    hold(&t, &["a", "b"]);
    let mut w = pytest(&t, r#","env":{"PYTHONPATH":"lib{slot}"}"#);
    w.until("one", |_| ran(&t).len() == 1);
    w.until("the other waits", |w| w.e.active_tiers().count() == 2);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(ran(&t).len(), 1);
    release(&t, "a");
    release(&t, "b");
    w.settled();
    let ran = ran(&t);
    assert!(ran.iter().all(|r| r.ends_with(" 1")), "{ran:?}");
    for file in FILES {
        assert_eq!(w.said(file), [PASS], "{file}");
    }
    w.e.shutdown().unwrap();
}

#[test]
fn an_edit_is_listed_and_run_beside_a_run() {
    let t = Scratch::new("beside-listing");
    fs::write(t.0.join("hold-a"), "").unwrap();
    let mut w = pytest(&t, "");
    w.until("the first", |w| w.said(FILES[1]) == [PASS]);
    let test = fs::read_to_string(t.0.join("repo").join(FILES[1])).unwrap();
    t.write(
        FILES[1],
        &format!("{test}\ndef test_more(): assert False\n"),
    );
    w.until("the edit", |w| w.said(FILES[1]).len() == 2);
    assert!(w.said(FILES[0]).is_empty(), "{:?}", w.batches);
    release(&t, "a");
    w.settled();
    assert_eq!(w.said(FILES[0]), [PASS]);
    w.e.shutdown().unwrap();
}

/// Nobody can tell whether this cut run ended: its container goes, and the run
/// beside it has no result.
#[test]
fn a_run_whose_container_was_closed_leaves_no_result() {
    let t = Scratch::new("beside-closed");
    fs::write(t.0.join("ids"), "").unwrap();
    hold(&t, &["a", "b"]);
    let mut w = pytest(&t, "");
    both(&t, &mut w, 1);
    forget(&t);
    let test = fs::read_to_string(t.0.join("repo").join(FILES[1])).unwrap();
    t.write(FILES[1], &format!("{test}\ndef test_more(): pass\n"));
    w.until("closed", |_| count(&t, "rm") == 1);
    w.until("again", |_| ran(&t).len() == 2);
    release(&t, "a");
    release(&t, "b");
    w.settled();
    for file in FILES {
        let said = w.said(file);
        let (last, before) = said.split_last().unwrap();
        assert_eq!(last, &PASS, "{file}: {:?}", w.batches);
        assert!(
            !before.is_empty()
                && before
                    .iter()
                    .all(|s| s.0 != Decision::Accepted && s.1.is_none()),
            "{file}: {:?}",
            w.batches
        );
    }
    w.e.shutdown().unwrap();
}

/// The processes of pytest with this file.
#[cfg(target_os = "linux")]
fn pythons(t: &Scratch, file: &str) -> usize {
    let top = t.0.to_str().unwrap();
    let ours = |line: &[u8]| {
        let line = String::from_utf8_lossy(line);
        let words: Vec<_> = line.split('\0').collect();
        words[0].contains("python") && line.contains(top) && line.contains(file)
    };
    (fs::read_dir("/proc").unwrap().flatten())
        .filter_map(|p| fs::read(p.path().join("cmdline")).ok())
        .filter(|line| ours(line))
        .count()
}

/// The next edit comes while the tests of the last one run. Only they end.
#[cfg(target_os = "linux")]
#[test]
fn a_cut_run_of_pytest_leaves_its_container_and_the_run_beside_it() {
    let t = Scratch::new("beside-cut-pytest");
    fs::write(t.0.join("daemon"), "").unwrap();
    hold(&t, &["a", "b"]);
    let mut w = pytest(&t, "");
    both(&t, &mut w, 1);
    forget(&t);
    let test = fs::read_to_string(t.0.join("repo").join(FILES[1])).unwrap();
    t.write(
        FILES[1],
        &format!("{test}\ndef test_more(): assert False\n"),
    );
    w.until("again", |_| !ran(&t).is_empty());
    assert_eq!(pythons(&t, FILES[1]), 1, "the cut one goes on");
    assert_eq!(pythons(&t, FILES[0]), 1);
    release(&t, "a");
    release(&t, "b");
    w.settled();
    assert_eq!(w.said(FILES[0]), [PASS]);
    assert_eq!(w.said(FILES[1]).last().unwrap().0, Decision::Accepted);
    assert_eq!(ran(&t).len(), 1);
    assert_eq!(count(&t, "run") + count(&t, "rm"), 0, "{:?}", calls(&t));
    w.e.shutdown().unwrap();
}

/// One edit is listed once, and the end of its run asks once whether that
/// listing stands. Each question takes one look at the container, and pytest
/// starts after a look of its own.
fn an_edit_is_listed_once(
    t: &Scratch,
    mut w: Watched,
    path: &str,
    texts: [&str; 2],
    (looks, opened): (usize, usize),
) {
    w.settled();
    for text in texts {
        let runs = w.batches.len();
        let keyed = w.e.key_steps();
        forget(t);
        t.write(path, text);
        w.until("the edit", |w| w.batches.len() > runs);
        w.settled();
        assert_eq!(w.e.key_steps(), keyed + 1);
        assert_eq!(count(t, "inspect"), looks, "{:?}", calls(t));
        // An open shell or host takes the run too. One stays, and the second of
        // two batches at once opens another.
        assert_eq!(count(t, "exec"), opened, "{:?}", calls(t));
    }
    w.e.shutdown().unwrap();
}
#[test]
fn an_edit_of_a_pytest_project_is_listed_once() {
    let t = Scratch::new("beside-once-pytest");
    an_edit_is_listed_once(&t, pytest(&t, ""), "m.py", ["V = 2\n", "V = 3\n"], (3, 1));
}
/// The look that its listing needs goes on meanwhile. It ends here only when
/// the graph was asked for.
#[test]
fn a_pytest_project_is_listed_beside_the_look_at_its_container() {
    let t = Scratch::new("beside-look");
    let mut w = pytest(&t, "");
    w.settled();
    let runs = w.batches.len();
    forget(&t);
    fs::write(t.0.join("meet"), "").unwrap();
    t.write("m.py", "V = 0\n");
    w.until("the edit", |w| w.batches.len() > runs);
    w.settled();
    assert_eq!(count(&t, "alone"), 0, "{:?}", calls(&t));
    assert_eq!(count(&t, "listed"), 1, "{:?}", calls(&t));
    assert_eq!(w.said(FILES[0]), [PASS, FAIL]);
    w.e.shutdown().unwrap();
}

/// The image of the target is another one by then: that graph counts for
/// nothing, and the files are listed and run in a new container.
#[test]
fn a_graph_of_a_container_whose_image_moved_meanwhile_counts_for_nothing() {
    let t = Scratch::new("beside-look-image");
    let mut w = pytest(&t, "");
    w.settled();
    let key = |w: &Watched| {
        w.e.status()
            .files
            .iter()
            .map(|f| f.key.clone())
            .collect::<Vec<_>>()
    };
    let before = key(&w);
    forget(&t);
    fs::write(t.0.join("rebuilt"), "").unwrap();
    t.write("m.py", "V = 0\n");
    w.until("the edit", |w| w.said(FILES[1]).last() == Some(&FAIL));
    w.settled();
    assert_eq!(count(&t, "run"), 1, "{:?}", calls(&t));
    assert!(count(&t, "listed") > 1, "{:?}", calls(&t));
    assert!(key(&w).iter().zip(&before).all(|(a, b)| a != b));
    w.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn an_edit_of_a_node_project_is_listed_once() {
    let t = Scratch::new("beside-once-node");
    let mut w = nodes(&t);
    both_nodes(&t, &mut w);
    release(&t, "x");
    release(&t, "y");
    let texts = ["export default 1; //", "export default 1; // 2"];
    an_edit_is_listed_once(&t, w, "x.mjs", texts, (2, 0));
}

/// Git ignores the packages. The answer that a listing stands is of a time
/// after the runs, so neither of them counts.
#[test]
fn packages_that_move_during_two_runs_leave_no_result() {
    let t = Scratch::new("beside-packages");
    hold(&t, &["a", "b"]);
    let mut w = pytest(&t, "");
    both(&t, &mut w, 1);
    let hook = crate::python::site(&t).join("extra.pth");
    fs::write(&hook, "import os; os.environ['PTH_982']='1'\n").unwrap();
    release(&t, "a");
    release(&t, "b");
    w.settled();
    for file in FILES {
        let said = w.said(file);
        assert_ne!(said[0].0, Decision::Accepted, "{file}: {:?}", w.batches);
        assert_eq!(said.last(), Some(&PASS), "{file}");
    }
    w.e.shutdown().unwrap();
}

/// Two node:test files, that both run.
fn nodes(t: &Scratch) -> Watched {
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    for name in ["x", "y"] {
        file(t, &format!("{name}.test.mjs"));
    }
    hold(t, &["x", "y"]);
    Watched::new(js_with(t, |_| ()))
}
fn both_nodes(t: &Scratch, w: &mut Watched) {
    w.until("both", |_| {
        ran(t).into_iter().collect::<BTreeSet<_>>() == ["x".to_owned(), "y".to_owned()].into()
    });
    fs::remove_file(t.0.join("ran")).unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn node_files_run_at_once_on_the_open_host() {
    let t = Scratch::new("beside-node");
    let mut w = nodes(&t);
    both_nodes(&t, &mut w);
    release(&t, "x");
    w.until("one", |w| w.said("x.test.mjs") == [PASS]);
    assert!(w.said("y.test.mjs").is_empty(), "{:?}", w.batches);
    release(&t, "y");
    w.settled();
    assert_eq!(w.said("y.test.mjs"), [PASS]);
    assert_eq!(count(&t, "hosted"), 1, "{:?}", calls(&t));
    w.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn runs_that_were_lost_with_one_host_all_run_again() {
    let t = Scratch::new("beside-lost");
    let mut w = nodes(&t);
    both_nodes(&t, &mut w);
    let host = fs::read_to_string(t.0.join("host-pid")).unwrap();
    let killed = Command::new("/bin/kill")
        .args(["-KILL", host.trim()])
        .status();
    assert!(killed.unwrap().success());
    both_nodes(&t, &mut w);
    release(&t, "x");
    release(&t, "y");
    w.settled();
    for file in ["x.test.mjs", "y.test.mjs"] {
        assert_eq!(w.said(file), [PASS], "{:?}", w.batches);
    }
    // Both in hosts of their own, after one loss.
    assert_eq!(count(&t, "payload"), 2, "{:?}", calls(&t));
    assert_eq!(count(&t, "rm"), 1, "{:?}", calls(&t));
    w.e.shutdown().unwrap();
}

/// A cut run ends on the host, and the one beside it goes on there.
#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn an_edit_cuts_only_its_own_run() {
    let t = Scratch::new("beside-cut");
    let mut w = nodes(&t);
    both_nodes(&t, &mut w);
    t.write("x.mjs", "export default 2;");
    release(&t, "x");
    w.until("the edit", |w| w.said("x.test.mjs").last() == Some(&FAIL));
    assert!(w.said("y.test.mjs").is_empty(), "{:?}", w.batches);
    release(&t, "y");
    w.settled();
    assert_eq!(w.said("y.test.mjs"), [PASS]);
    assert_eq!(count(&t, "hosted"), 1, "{:?}", calls(&t));
    assert_eq!(count(&t, "rm"), 0, "{:?}", calls(&t));
    w.e.shutdown().unwrap();
}

/// The two files are one tier. Only the unfinished one is reached by the
/// second edit. Its sibling's complete failure must still be verified.
#[test]
fn a_partly_barred_batch_keeps_the_other_file() {
    let t = Scratch::new("partly-barred");
    let mut w = pytest(&t, "");
    w.settled();
    fs::remove_file(t.0.join("ran")).unwrap();
    hold(&t, &["a"]);
    t.write("m.py", "V = 0\n");
    both(&t, &mut w, 0);
    assert_eq!(w.e.active_tiers().count(), 1);
    let before = w.e.control().revision;
    t.write(FILES[0], "def test_fixed(): pass\n");
    w.until("bar a", |w| w.e.control().revision > before);
    release(&t, "a");
    w.settled();
    assert_eq!(w.said(FILES[1]), [PASS, FAIL]);
    let both = w.batches.iter().find(|b| b.files.len() == 2).unwrap();
    let a = both.files.iter().find(|f| f.file.path == FILES[0]).unwrap();
    assert_ne!(a.decision, Decision::Accepted);
    assert_eq!(w.said(FILES[0]).last(), Some(&PASS));
    w.e.shutdown().unwrap();
}
