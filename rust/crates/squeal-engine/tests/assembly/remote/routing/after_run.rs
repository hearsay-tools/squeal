//! 032-1032: over a slow connection each round trip counts. Questions before a
//! run and after an edit go together. When a run has ended, its own lane is
//! asked whether its listing still stands, and no other lane is.
use super::*;
use crate::discovery::busy::now;
use crate::lanes::{FAIL, PASS, Watched, both};

const JS: [&str; 2] = ["a.test.mjs", "v.spec.mjs"];
const PY: [&str; 2] = ["a.test.mjs", "test_sample.py"];

/// Two runners there, and Vitest is one of them. Every file has run once.
fn remote(name: &str, files: [&str; 2]) -> (Scratch, Watched) {
    remote_in(both(name, ""), files)
}
fn remote_in(t: Scratch, files: [&str; 2]) -> (Scratch, Watched) {
    let python = files == PY;
    if python {
        t.write("squeal.config.json", r#"{"pytest":[{"name":"py","python":"./none","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    }
    for path in files.iter().chain(&["setup.mjs"]) {
        t.write(path, "1\n");
    }
    let split = if python { "mixedPython" } else { "split" };
    let mut peer = squeal_json::Object::new();
    peer.insert("files", Value::Array(files.map(Value::from).into()));
    peer.insert("trace", true);
    peer.insert("imports", true);
    peer.insert(split, true);
    peer.insert("configFiles", array!["setup.mjs"]);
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
    for (files, path, questions) in [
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
        assert_eq!(there, questions.map(|c| (own, c)), "{calls:?}");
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

/// Whether each of these calls came after the first `from`.
fn came(t: &Scratch, from: usize, wanted: &[&str]) -> bool {
    let calls = calls(t).split_off(from);
    wanted.iter().all(|w| match w.strip_prefix("held ") {
        Some(held) => calls.iter().any(|(pid, c)| pid == "held" && c == held),
        None => calls.iter().any(|(_, c)| c == w),
    })
}

/// The walks and the environment, then the machine, the environment and its
/// files. Nothing of a group waits for the answer to another of it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_questions_before_a_run_go_together() {
    for (files, path) in [(JS, "a.test.mjs"), (PY, "test_sample.py")] {
        let (t, mut w) = remote("before-run", files);
        let gates = ["closure", "coreEnvironment"].map(|m| t.0.join(format!("hold-{m}")));
        gates.iter().for_each(|gate| fs::write(gate, "").unwrap());
        let from = calls(&t).len();
        let known = w.e.status().files;
        let file = known.iter().find(|f| f.file.path == path).unwrap();
        w.e.request_live_forced(std::slice::from_ref(&file.file))
            .unwrap();
        w.until("walks", |_| {
            came(&t, from, &["held closure", "there environment"])
        });
        let from = calls(&t).len();
        fs::remove_file(&gates[0]).unwrap();
        let machine = ["held coreEnvironment", "there environment", "there blobs"];
        w.until("machine", |_| came(&t, from, &machine));
        fs::remove_file(&gates[1]).unwrap();
        w.until("ended", |w| w.said(path) == [PASS, PASS]);
        w.settled();
        w.e.shutdown().unwrap();
    }
}

/// The lane has named the bytes of its setup file, and not its machine yet.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_setup_file_that_changes_between_the_questions_before_a_run_is_seen() {
    let (t, mut w) = remote("before-edit", JS);
    let gate = t.0.join("hold-coreEnvironment");
    fs::write(&gate, "").unwrap();
    let from = calls(&t).len();
    let file = w.e.status().files[0].file.clone();
    w.e.request_live_forced(&[file]).unwrap();
    let machine = ["held coreEnvironment", "there blobs"];
    w.until("machine", |_| came(&t, from, &machine));
    fs::write(t.0.join("fails"), JS.join("\n")).unwrap();
    t.write("setup.mjs", "2\n");
    fs::remove_file(&gate).unwrap();
    w.until("both fail", |w| {
        JS.iter().all(|path| w.said(path).last() == Some(&FAIL))
    });
    w.settled();
    for path in JS {
        let passes = w.said(path).iter().filter(|s| **s == PASS).count();
        assert_eq!(passes, 1, "{:?}", w.said(path));
    }
    w.e.shutdown().unwrap();
}

/// Nobody waits for the tests of a setup file, so its edit cuts no run. What it
/// moved would then rest as after a cut, for 20 s (032-1076).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_setup_file_that_changes_during_a_run_makes_no_test_wait() {
    let (t, mut w) = remote("during-edit", JS);
    let gate = hold(&t, &mut w, JS[1]);
    let revision = w.e.status().revision;
    fs::write(t.0.join("fails"), JS.join("\n")).unwrap();
    t.write("setup.mjs", "2\n");
    w.until("seen", |w| w.e.status().revision > revision);
    fs::remove_file(&gate).unwrap();
    let end = Instant::now() + Duration::from_secs(12);
    w.until("both fail", |w| {
        let late = Instant::now() > end;
        assert!(!late, "{:?}", JS.map(|path| w.said(path)));
        JS.iter().all(|path| w.said(path).last() == Some(&FAIL))
    });
    w.settled();
    w.e.shutdown().unwrap();
}

/// Each lane has its own connection. A second edit takes back what the lanes
/// were asked, and keeps the walks that it does not reach.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_asks_every_connected_lane_at_once() {
    for (files, twice) in [(JS, false), (JS, true), (PY, false), (PY, true)] {
        let [path, other] = files;
        let (t, mut w) = remote("lanes-at-once", files);
        let ran = format!(" {other}");
        let all = calls(&t);
        let there = |c: &str| c.starts_with("ran there") && c.ends_with(&ran);
        let lane = &all.iter().find(|(_, c)| there(c)).unwrap().0;
        let gate = t.0.join("hold-testFiles");
        fs::write(&gate, "").unwrap();
        let held = |n: usize| {
            let calls = calls(&t).split_off(all.len());
            let held = calls.iter().filter(|c| c.0 == "held");
            held.filter(|(_, c)| c == "testFiles").count() >= n
        };
        fs::write(t.0.join("fails"), path).unwrap();
        t.write(path, "2\n");
        w.until("both lanes", |_| held(2));
        if twice {
            let revision = w.e.status().revision;
            t.write(path, "3\n");
            w.until("the second edit", |w| w.e.status().revision > revision);
        }
        fs::remove_file(&gate).unwrap();
        w.until("told", |w| w.said(path).last() == Some(&FAIL));
        w.settled();
        assert_eq!(w.said(path), [PASS, FAIL]);
        assert_eq!(w.said(other), [PASS]);
        if files == JS {
            let calls = calls(&t).split_off(all.len());
            let walks = |c: &&(String, String)| c.0 == *lane && c.1 == "there closure";
            assert_eq!(calls.iter().filter(walks).count(), 0, "{twice}: {calls:?}");
        }
        w.e.shutdown().unwrap();
    }
}

/// How many sessions the machine has opened.
fn starts(t: &Scratch) -> usize {
    let calls = calls(t).into_iter();
    calls.filter(|(_, c)| c.starts_with("start ")).count()
}
/// Hooks use the other results also while the look that closes the listing after
/// a run is due (032-1220). They compare them with what git says at that moment:
/// nobody tells of an edit of an ignore list outside the worktree.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_comparison_before_the_closing_look_finds_a_file_that_git_ignored() {
    use squeal_engine::assembly::Standing;
    for edit in [false, true] {
        let t = both("closing-look", r#","inputs":["data/**"]"#);
        fs::create_dir(t.0.join("repo/data")).unwrap();
        t.write("data/x.extra", "1\n");
        t.write("read.txt", "1\n");
        let list = t.0.join("ignored");
        fs::write(&list, "*.extra\n").unwrap();
        crate::scratch::git(&t, &["config", "core.excludesFile", list.to_str().unwrap()]);
        crate::git_look::commit(&t, "first");
        let (t, mut w) = remote_in(t, JS);
        let old = key(&w, JS[1]);
        // Only a run that reads something new is followed by a listing.
        let reads = r#"{"a.test.mjs":{"paths":["read.txt"]}}"#;
        fs::write(t.0.join("reads"), reads).unwrap();
        fs::write(t.0.join("guest"), r#"{"read.txt":true}"#).unwrap();
        let gate = hold(&t, &mut w, JS[0]);
        fs::remove_file(&gate).unwrap();
        w.until("the closing look", |w| {
            let c = w.e.control();
            c.settling && c.standing == Standing::Yes && w.e.closes_listing()
        });
        assert_eq!(w.said(JS[0]), [PASS], "the second result is not saved yet");
        if edit {
            fs::write(&list, "").unwrap();
        }
        assert_eq!(w.e.confirm_inputs(1_000).unwrap(), !edit);
        if edit {
            w.until("the new key", |w| key(w, JS[1]) != old);
            assert_eq!(w.said(JS[1]), [PASS]);
            // Its next run is no edit's, so it waits until all was quiet for long.
            until(|| {
                w.batches.extend(pump(&mut w.e, now() + 200_000));
                w.said(JS[1]).len() == 2
            });
        } else {
            w.settled();
            assert_eq!(key(&w, JS[1]), old);
        }
        w.e.shutdown().unwrap();
    }
}

/// A hook asks pytest's machine whether its install stands, and that takes a
/// round trip. A result that is saved meanwhile says nothing of the install:
/// every runner keeps its session.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_hook_that_asks_a_machine_meanwhile_restarts_no_runner() {
    for moves in [false, true] {
        let (t, mut w) = remote("hook-asks", PY);
        let old = key(&w, PY[1]);
        let gate = hold(&t, &mut w, PY[0]);
        let before = starts(&t);
        let from = calls(&t).len();
        let answer = t.0.join("hold-recheck");
        fs::write(&answer, "").unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        assert_eq!(w.e.poll_confirm_inputs(1_000, end).unwrap(), None);
        w.until("asked", |_| came(&t, from, &["held recheck"]));
        fs::remove_file(&gate).unwrap();
        w.until("saved", |w| w.said(PY[0]) == [PASS, PASS]);
        if moves {
            fs::write(t.0.join("py-hash"), "moved").unwrap();
        }
        fs::remove_file(&answer).unwrap();
        let stands = loop {
            if let Some(stands) = w.e.poll_confirm_inputs(1_000, end).unwrap() {
                break stands;
            }
            std::thread::sleep(Duration::from_millis(3));
        };
        assert_eq!(stands, !moves);
        if moves {
            w.until("again", |w| key(w, PY[1]) != old);
        }
        w.settled();
        if !moves {
            assert_eq!(starts(&t), before, "{:?}", calls(&t));
            assert_eq!(w.said(PY[1]), [PASS]);
        }
        w.e.shutdown().unwrap();
    }
}

/// The same for the look that the watch takes every 30 s.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_look_of_the_watch_during_a_hooks_question_restarts_no_runner() {
    let (t, mut w) = remote("look-asks", PY);
    let before = starts(&t);
    let from = calls(&t).len();
    let answer = t.0.join("hold-recheck");
    fs::write(&answer, "").unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    assert_eq!(w.e.poll_confirm_inputs(1_000, end).unwrap(), None);
    w.until("asked", |_| came(&t, from, &["held recheck"]));
    // Unconfirmed while the look is due: the hook asks again.
    let mut turn = || {
        w.batches.extend(pump(&mut w.e, now() + 31_000));
        std::thread::sleep(Duration::from_millis(3));
        w.e.poll_confirm_inputs(1_000, end).unwrap()
    };
    for _ in 0..20 {
        assert_ne!(turn(), Some(true));
    }
    fs::remove_file(&answer).unwrap();
    while turn() != Some(true) {}
    assert_eq!(starts(&t), before, "{:?}", calls(&t));
    for path in PY {
        assert_eq!(w.said(path), [PASS]);
    }
    w.e.shutdown().unwrap();
}
