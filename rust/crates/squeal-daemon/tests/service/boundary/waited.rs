//! 032-625: beside a comparison that no hook has the time for, one hook of an
//! agent waits for the engine in vain. For a while the next ones tell what the
//! record can tell at once. They ask all the same where it cannot.
use super::late::other;
use super::settling::tree::*;
use super::told::fails;
use super::unknown::{B, C, Git, again, begun, engine};
use super::*;
use crate::hook_read::ASKED;

/// Without the engine and without a proof of its own.
const UNPROVEN: &str = "workspace not confirmed.";

/// `t` was told of the failure of `b` as recorded, after a wait in vain. Its
/// peer has not waited.
fn waited() -> (Fixture, Tree, Git, Tree) {
    let (f, t, git) = begun();
    let peer = other(&f, &t);
    peer.silent(&f);
    git.set(".crawl", true);
    wait(|| {
        let _ = engine(&f, &t).fresh(end());
        engine(&f, &t).comparison() >= Duration::from_millis(800)
    });
    failure(&f, &t, B);
    let text = asks(1, || t.batch(&f));
    assert!(!told(Ok(text), FAILED, B).contains(UNPROVEN));
    (f, t, git, peer)
}

fn failure(f: &Fixture, t: &Tree, name: &str) {
    fails(t, &[name]);
    again(f, t, name);
    known(f, t, name, 1);
}

fn known(f: &Fixture, t: &Tree, name: &str, failures: i64) {
    wait(|| {
        let v = t.status(f);
        let rows = v["files"].as_array().unwrap();
        let row = rows.iter().find(|r| r["path"] == name).unwrap();
        v["observation"]["running"].as_bool() == Some(false)
            && row["known"]["fail"].as_i64() == Some(failures)
    });
}

/// What a hook tells that asks the engine so many times.
#[track_caller]
fn asks(times: usize, hook: impl FnOnce() -> Result<Option<String>, Refusal>) -> Option<String> {
    let before = ASKED.get();
    let text = hook().unwrap();
    assert_eq!(ASKED.get() - before, times, "{text:?}");
    text
}

fn edited(f: &Fixture, t: &Tree) -> Result<Option<String>, Refusal> {
    let tool = Event::PostToolBatch { edited: true };
    let mut hook = event(Harness::ClaudeCode, "main", None, tool);
    hook.session = t.session.as_str().into();
    let Reply::Answer { answer, report, .. } = t.hook(f, &hook)? else {
        panic!("expected an answer")
    };
    if let Some(report) = report {
        t.accept(f, &hook, report);
    }
    Ok(match answer {
        Answer::Context(text) => Some(text.as_str().unwrap().into()),
        _ => None,
    })
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_after_a_wait_in_vain_is_told_at_once() {
    let (f, t, _git, peer) = waited();
    failure(&f, &t, C);
    let text = told(Ok(asks(0, || t.batch(&f))), FAILED, C);
    assert!(!text.contains(UNPROVEN), "{text}");
    assert_eq!(asks(0, || t.batch(&f)), None);
    // The wait of one agent says nothing of another.
    let text = asks(1, || peer.batch(&f));
    told(Ok(text), FAILED, C);
}

/// The same inputs on the disk prove the fix. After a change of them the hook
/// asks the engine, and tells no fix.
#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_after_a_wait_in_vain_is_told_only_with_its_proof() {
    for changed in [false, true] {
        let (f, t, ..) = waited();
        fails(&t, &[]);
        again(&f, &t, B);
        known(&f, &t, B, 0);
        if changed {
            fs::write(t.root.join(B), format!("{PASS}// newer")).unwrap();
            assert_eq!(asks(1, || t.batch(&f)), None);
        } else {
            told(Ok(asks(0, || t.batch(&f))), FIXED, B);
        }
    }
}

/// Beside a failure as well: the record holds the fix back, so the hook asks,
/// as without a wait before it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_beside_an_unproved_fix_does_not_hide_it() {
    let (f, t, ..) = waited();
    fails(&t, &[C]);
    for (name, failures) in [(B, 0), (C, 1)] {
        again(&f, &t, name);
        known(&f, &t, name, failures);
    }
    // An input of `b` where its run had found none.
    let sql = "UPDATE test_files SET closure_paths=json_insert(closure_paths,'$[#]','made')
        WHERE path='b.test.mjs'";
    super::busy::write(&f.service.writers[0], sql);
    fs::write(t.root.join("made"), "").unwrap();
    let text = told(Ok(asks(1, || t.batch(&f))), FAILED, C);
    assert!(!text.contains(FIXED), "{text}");
}

/// The engine takes an edit in before it answers, so the hook of one asks.
#[test]
#[ignore = "requires paired Node executables"]
fn the_hook_of_an_edit_asks_also_after_a_wait_in_vain() {
    let (f, t, ..) = waited();
    failure(&f, &t, C);
    told(Ok(asks(1, || edited(&f, &t))), FAILED, C);
}

/// Again fast, the comparison is worth its wait.
#[test]
#[ignore = "requires paired Node executables"]
fn a_comparison_that_is_fast_again_is_asked_for() {
    let (f, t, git, _) = waited();
    git.set(".crawl", false);
    wait(|| {
        let _ = engine(&f, &t).fresh(end());
        engine(&f, &t).comparison() < Duration::from_millis(200)
    });
    failure(&f, &t, C);
    let text = told(Ok(asks(1, || t.batch(&f))), FAILED, C);
    assert!(!text.contains(UNPROVEN), "{text}");
}
