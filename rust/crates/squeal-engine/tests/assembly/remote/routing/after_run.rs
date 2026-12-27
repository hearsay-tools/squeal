//! 032-1032: a run on a machine has ended. Its own lane is asked whether its
//! listing still stands, in one round trip, and no other lane is.
use super::*;
use crate::lanes::{FAIL, PASS, Watched, both};

const JS: [&str; 2] = ["a.test.mjs", "v.spec.mjs"];
const PY: [&str; 2] = ["a.test.mjs", "test_sample.py"];

/// Two runners there. Every file has run once.
fn remote(name: &str, files: [&str; 2]) -> (Scratch, Watched) {
    let t = both(name, "");
    let python = files == PY;
    if python {
        t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"pytest":[{"name":"py","python":"./none","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    }
    for path in files {
        t.write(path, "1\n");
    }
    let split = if python { "mixedPython" } else { "split" };
    let mut peer = squeal_json::Object::new();
    peer.insert("files", Value::Array(files.map(Value::from).into()));
    peer.insert("trace", true);
    peer.insert("imports", true);
    peer.insert(split, true);
    let e = setup(&t, lane("box", "not-run"), peer.into());
    e.wake_remote(true).unwrap();
    let mut w = Watched::new(e);
    w.settled();
    for path in files {
        assert_eq!(w.said(path), [PASS]);
    }
    (t, w)
}
/// What each peer process was asked, in order.
fn calls(t: &Scratch) -> Vec<(String, String)> {
    let all = fs::read_to_string(t.0.join("calls")).unwrap();
    let words = all.lines().filter_map(|l| l.split_once(' '));
    words.map(|(pid, call)| (pid.into(), call.into())).collect()
}
/// Runs `path` again and stops it there.
fn hold(t: &Scratch, w: &mut Watched, path: &str) -> std::path::PathBuf {
    let gate = t.0.join(format!("hold-run-{path}"));
    fs::write(&gate, "").unwrap();
    let files = w.e.status().files;
    let file = files.iter().find(|f| f.file.path == path).unwrap();
    w.e.request_live_forced(std::slice::from_ref(&file.file))
        .unwrap();
    let open = format!("open {path}");
    w.until("open", |_| calls(t).iter().any(|(_, c)| *c == open));
    gate
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_that_ended_asks_its_own_lane_once_and_no_other() {
    for (files, path, asked) in [
        (JS, "a.test.mjs", ["there environment", "there testFiles"]),
        (JS, "v.spec.mjs", ["there environment", "there testFiles"]),
        (PY, "test_sample.py", ["there environment", "there recheck"]),
    ] {
        let (t, mut w) = remote("after-run", files);
        let gate = hold(&t, &mut w, path);
        let before = calls(&t).len();
        // Both questions are on their way before one of them is answered.
        let answers = t.0.join("hold-environment");
        fs::write(&answers, "").unwrap();
        fs::remove_file(gate).unwrap();
        let now = |t: &Scratch| calls(t).split_off(before);
        w.until("asked", |_| asked(&t));
        fs::remove_file(answers).unwrap();
        w.until("ended", |w| w.said(path).len() == 2);
        assert_eq!(w.said(path), [PASS, PASS]);
        let calls = now(&t);
        let ran = calls.iter().find(|(_, c)| c.starts_with("ran there"));
        let own = &ran.unwrap().0;
        let mut there: Vec<_> = calls
            .iter()
            .filter(|(_, c)| c.starts_with("there ") && c != "there cancel")
            .map(|(pid, c)| (pid, c.as_str()))
            .collect();
        there.sort_unstable();
        assert_eq!(there, asked.map(|c| (own, c)), "{calls:?}");
        w.settled();
        w.e.shutdown().unwrap();
    }
}

/// Nobody edits anything here: only the machine has another install.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_install_that_moved_during_the_run_or_between_the_questions_refuses_it() {
    for (files, path, install, between) in [
        (
            JS,
            "a.test.mjs",
            ("resolved", r#"{"alias":"moved"}"#),
            false,
        ),
        (JS, "a.test.mjs", ("resolved", r#"{"alias":"moved"}"#), true),
        (PY, "test_sample.py", ("py-hash", "moved"), false),
    ] {
        let (t, mut w) = remote("after-install", files);
        let old = key(&w, path);
        let gate = hold(&t, &mut w, path);
        let moves = || fs::write(t.0.join(install.0), install.1).unwrap();
        if between {
            let answers = t.0.join("hold-environment");
            fs::write(&answers, "").unwrap();
            fs::remove_file(gate).unwrap();
            // The other question has its answer by now, or gets it at once.
            w.until("asked", |_| asked(&t));
            moves();
            fs::remove_file(answers).unwrap();
        } else {
            moves();
            fs::remove_file(gate).unwrap();
        }
        w.until("refused", |w| w.said(path).len() > 1);
        assert_ne!(w.said(path)[1].0, Decision::Accepted, "{path} {between}");
        w.until("again", |w| key(w, path) != old);
        w.settled();
        w.e.shutdown().unwrap();
    }
}
/// A lane has the question for its environment, and holds the answer.
fn asked(t: &Scratch) -> bool {
    let held = |(pid, call): &(String, String)| pid == "held" && call == "environment";
    calls(t).iter().any(held)
}
fn key(w: &Watched, path: &str) -> String {
    let files = w.e.status().files;
    let file = files.iter().find(|f| f.file.path == path).unwrap();
    file.key.clone()
}

/// The worktree is read after the answers, for every runner.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_between_the_questions_or_of_another_runner_is_seen() {
    let (t, mut w) = remote("after-edit", JS);
    let gate = hold(&t, &mut w, "a.test.mjs");
    let answers = t.0.join("hold-environment");
    fs::write(&answers, "").unwrap();
    fs::remove_file(gate).unwrap();
    w.until("asked", |_| asked(&t));
    fs::write(t.0.join("fails"), "a.test.mjs").unwrap();
    t.write("a.test.mjs", "2\n");
    fs::remove_file(&answers).unwrap();
    w.until("the edit", |w| w.said("a.test.mjs").last() == Some(&FAIL));
    let said = w.said("a.test.mjs");
    let passes = said.iter().filter(|s| **s == PASS).count();
    assert_eq!(passes, 1, "{said:?}");

    // And one of the other runner's file, while this one runs.
    w.settled();
    let gate = hold(&t, &mut w, "a.test.mjs");
    fs::write(t.0.join("fails"), "a.test.mjs\nv.spec.mjs").unwrap();
    t.write("v.spec.mjs", "2\n");
    fs::remove_file(gate).unwrap();
    w.until("the other edit", |w| w.said("v.spec.mjs").len() == 2);
    w.settled();
    assert_eq!(w.said("v.spec.mjs"), [PASS, FAIL]);
    w.e.shutdown().unwrap();
}
