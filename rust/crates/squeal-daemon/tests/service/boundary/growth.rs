//! 032-525: a run of one worktree reads something new. Only the test file it
//! names loses its key in the other worktree, whose hooks keep telling the
//! rest. The other lane holds its next list, so the time without a new
//! publication stays open.
use super::settling::tree::*;
use super::{busy::logged, *};

/// `t`'s next run of `name` reports `row`; returns once the store has it.
pub(super) fn reads(f: &Fixture, t: &Tree, name: &str, row: &str) {
    let growth = || {
        crate::writer::snapshot(
            &f.service.scratch,
            squeal_store::StoreKind::Main,
            crate::inventory::stamp,
        )
        .unwrap()
    };
    let before = growth();
    fs::write(t.home.join("reads"), format!(r#"{{"{name}":{row}}}"#)).unwrap();
    t.force(f, name);
    wait(|| growth() != before);
}

/// `second` has an untold failure of `a`, and waits for its lane because of
/// what `first` read in `name`.
fn grown(name: &str, row: &str) -> (Fixture, Tree, Tree) {
    let (f, first) = start(peer_config());
    let second = first.second(&f);
    second.edit(&f, "a.test.mjs", "broken", "fail");
    second.hold("testFiles");
    let before = second.held("testFiles");
    reads(&f, &first, name, row);
    wait(|| second.held("testFiles") > before);
    second.stands(&f);
    let o = second.status(&f)["observation"].clone();
    assert_eq!(o["ready"].as_bool(), Some(false));
    assert_eq!(o["running"].as_bool(), Some(false));
    (f, first, second)
}

fn walks(t: &Tree) -> usize {
    let calls = fs::read_to_string(t.home.join("calls")).unwrap();
    calls
        .lines()
        .filter(|l| l.contains("there closure"))
        .count()
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_new_read_elsewhere_leaves_the_other_files_told() {
    thread::scope(|scope| {
        for row in [
            r#"{"paths":["tracked"]}"#,
            r#"{"directories":["new"]}"#,
            r#"{"directories":["new"],"recursive":["new"]}"#,
        ] {
            scope.spawn(move || {
                let (f, _first, t) = grown("b.test.mjs", row);
                let before = walks(&t);
                told(t.batch(&f), FAILED, "a.test.mjs");
                t.silent(&f);
                t.release("testFiles");
                // The file that grew runs here at its new key.
                t.settled(&f, "b.test.mjs", "pass");
                t.silent(&f);
                // Walked before and after that run, each time with a sample
                // of the kept walks. One whole list would be five.
                assert!(walks(&t) - before < 5, "{row}");
                t.edit(&f, "a.test.mjs", "repaired", "pass");
                told(t.batch(&f), FIXED, "a.test.mjs");
                t.silent(&f);
            });
        }
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_old_result_of_a_file_that_grew_is_not_told() {
    let (f, _first, t) = grown("a.test.mjs", r#"{"paths":["tracked"]}"#);
    t.batch(&f).unwrap_err();
    t.release("testFiles");
    // Its lane runs it again, and that result is told once.
    t.settled(&f, "a.test.mjs", "fail");
    told(t.batch(&f), FAILED, "a.test.mjs");
    t.silent(&f);
}

/// A startup read keys every file, also when a file's own read came with it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_startup_input_found_elsewhere_confirms_no_file() {
    let (f, first) = start(peer_config());
    let t = first.second(&f);
    t.edit(&f, "a.test.mjs", "broken", "fail");
    fs::write(first.home.join("startup"), "tracked").unwrap();
    t.hold("testFiles");
    let before = t.held("testFiles");
    reads(&f, &first, "b.test.mjs", r#"{"directories":["new"]}"#);
    wait(|| t.held("testFiles") > before);
    t.unconfirmed(&f);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_while_the_lane_lists_again_is_not_told_as_confirmed() {
    let (f, _first, t) = grown("b.test.mjs", r#"{"paths":["tracked"]}"#);
    fs::write(t.root.join("a.test.mjs"), format!("{PASS}// again")).unwrap();
    t.unconfirmed(&f);
    t.unconfirmed(&f);
    t.release("testFiles");
}

/// The other worktree's own run is executing at that moment.
#[test]
#[ignore = "requires paired Node executables"]
fn a_new_read_elsewhere_during_a_run_leaves_the_other_files_told() {
    let (f, first) = start(peer_config());
    let t = first.second(&f);
    t.edit(&f, "a.test.mjs", "broken", "fail");
    t.hold("run");
    t.request(&f, "c.test.mjs");
    wait(|| t.held("run") > 0);
    // Its next list waits too, or the moment without one is over in 10 ms.
    t.hold("testFiles");
    let before = t.held("testFiles");
    reads(&f, &first, "b.test.mjs", r#"{"paths":["tracked"]}"#);
    wait(|| t.held("testFiles") > before);
    assert_eq!(t.status(&f)["observation"]["ready"].as_bool(), Some(false));
    told(t.batch(&f), FAILED, "a.test.mjs");
    t.silent(&f);
    t.release("testFiles");
    t.release("run");
    t.settled(&f, "c.test.mjs", "pass");
    t.silent(&f);
}

/// Both read something new at once, each in a file of its own.
#[test]
#[ignore = "requires paired Node executables"]
fn two_worktrees_that_read_something_new_together_keep_their_own_news() {
    let (f, first) = start(peer_config());
    let second = first.second(&f);
    let trees = [(&first, "c.test.mjs"), (&second, "d.test.mjs")];
    for (t, name) in trees {
        t.edit(&f, "a.test.mjs", &t.session, "fail");
        let row = format!(r#"{{"{name}":{{"paths":["tracked"]}}}}"#);
        fs::write(t.home.join("reads"), row).unwrap();
        t.hold("run");
        t.request(&f, name);
        wait(|| t.held("run") > 0);
    }
    for (t, _) in trees {
        t.release("run");
    }
    for (t, name) in trees {
        t.settled(&f, name, "pass");
    }
    for (t, name) in trees {
        wait(|| t.status(&f)["observation"]["ready"].as_bool() == Some(true));
        t.settled(&f, name, "pass");
        told(t.batch(&f), FAILED, "a.test.mjs");
        t.silent(&f);
    }
}

/// Of two files with news, only the one that grew waits for its new key, also
/// when it grows between a hook's read and its last comparison. The hooks have
/// more than their shipping time. One that runs short of it tells what is
/// recorded, also of the file that grew: "workspace not confirmed", "stale".
#[test]
#[ignore = "requires paired Node executables"]
fn a_file_that_grew_does_not_hold_back_the_news_of_another() {
    for during in [false, true] {
        let (f, first) = start(peer_config());
        let t = first.second(&f);
        let (a, b) = ("a.test.mjs", "b.test.mjs");
        told::all(&f, &t, &[b], false, "listed");
        t.silent(&f);
        told::all(&f, &t, &[a, b], true, "broken");
        t.hold("testFiles");
        let grow = || {
            let before = t.held("testFiles");
            reads(&f, &first, b, r#"{"paths":["tracked"]}"#);
            wait(|| t.held("testFiles") > before);
            t.stands(&f);
        };
        let news = if during {
            told::beside(&f, &t, grow).0
        } else {
            grow();
            t.held_batch(&f)
        };
        let text = told(news, FAILED, a);
        // The header names edited files too.
        assert!(!text.contains("[app] b"), "during: {during}, {text}");
        // Its old result is no news, and this is not silence.
        t.held_batch(&f).unwrap_err();
        t.release("testFiles");
        t.settled(&f, b, "fail");
        assert!(!told(t.held_batch(&f), FAILED, "[app] b").contains("[app] a"));
        t.silent(&f);
    }
}

/// A repair of `a` has run, and nobody has heard of it. Then a run elsewhere
/// reads something new in `a`, so its pass has no key here until this lane has
/// listed again. A hook in that time says nothing of the pass, and it stays
/// owed: the first hook after it tells it, once. Also when the failure before
/// it was told beside an engine that could not confirm it, and when `a` broke
/// and was repaired again before any hook could tell the first repair.
#[test]
#[ignore = "requires paired Node executables"]
fn a_repair_that_waits_for_a_new_key_is_told_afterwards() {
    let a = "a.test.mjs";
    // Eight pairs of worktrees at once are too many for the three cores of a Mac runner.
    let at_once = if cfg!(target_os = "macos") { 2 } else { 8 };
    let cases: Vec<_> = (0..8).collect();
    for cases in cases.chunks(at_once) {
        thread::scope(|scope| {
            for &case in cases {
                let (stale, again, every) = (case & 1 != 0, case & 2 != 0, case & 4 != 0);
                scope.spawn(move || {
                    let case = format!("stale: {stale}, again: {again}, every file: {every}");
                    let (f, first) = start(peer_config());
                    let t = first.second(&f);
                    t.edit(&f, a, "broken", "fail");
                    if stale {
                        t.window(&f, "b.test.mjs");
                        t.stands(&f);
                        fs::write(t.root.join("c.test.mjs"), format!("{PASS}// newer")).unwrap();
                        let text = told(t.held_batch(&f), FAILED, a);
                        assert!(text.contains("workspace not confirmed."), "{case}: {text}");
                        t.release("testFiles");
                        for name in ["b.test.mjs", "c.test.mjs"] {
                            t.settled(&f, name, "pass");
                        }
                    } else {
                        told(t.held_batch(&f), FAILED, a);
                    }
                    t.silent(&f);
                    t.edit(&f, a, "repaired", "pass");

                    t.hold("testFiles");
                    let before = t.held("testFiles");
                    if every {
                        // Then nothing of the old publication stands.
                        fs::write(first.home.join("startup"), "tracked").unwrap();
                    }
                    reads(&f, &first, a, r#"{"paths":["tracked"]}"#);
                    wait(|| t.held("testFiles") > before);
                    if !every {
                        t.stands(&f);
                    }
                    logged();
                    for _ in 0..3 {
                        if let Ok(Some(text)) = t.batch(&f) {
                            assert!(!text.contains(FIXED), "{case}: {text}");
                        }
                    }
                    let log = logged().join("\n");
                    assert!(
                        !every || log.contains("held back a.test.mjs"),
                        "{case}: {log}"
                    );
                    t.release("testFiles");
                    t.settled(&f, a, "pass");
                    if again {
                        // It has passed since the failure that was told, so this is one more.
                        t.edit(&f, a, "broken", "fail");
                        told(t.held_batch(&f), FAILED, a);
                        t.silent(&f);
                        t.edit(&f, a, "repaired again", "pass");
                    }
                    told(t.held_batch(&f), FIXED, a);
                    t.silent(&f);
                });
            }
        });
    }
}
