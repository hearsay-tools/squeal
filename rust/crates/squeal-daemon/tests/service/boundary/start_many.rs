//! 032-665: a session that starts beside more failures than the record of its
//! start keeps. What the record only counts is as known to the session as the
//! rest: the prior view of each check decides what is new, never the record.
use super::settling::tree::*;
use super::told::all;
use super::*;
use crate::context::FEW;
use std::sync::Barrier;

fn prompt(session: &str) -> Hook {
    let main = Event::Prompt { interactive: true };
    let mut hook = event(Harness::ClaudeCode, "main", None, main);
    hook.session = session.into();
    hook
}

/// Every file fails, and a start keeps the first alone.
fn beside_failures() -> (Fixture, Tree) {
    let (f, t) = start(peer_config());
    all(&f, &t, &FILES, true, "broken");
    let id = squeal_store::layout::worktree_id_of_real_path(t.root.to_str().unwrap());
    FEW.lock().unwrap().push(id);
    (f, t)
}

/// Tells the start of a session. Its report is not voted on yet.
fn started(f: &Fixture, t: &Tree, session: &str) -> ReportId {
    // Beside another start the client asks again.
    let reply = loop {
        match t.hook(f, &prompt(session)) {
            Err(Refusal::Busy) => thread::sleep(Duration::from_millis(5)),
            reply => break reply.unwrap(),
        }
    };
    let Reply::Answer {
        report: Some(report),
        answer: Answer::Context(text),
        ..
    } = reply
    else {
        panic!("expected the start")
    };
    let text: String = text.as_str().unwrap().into();
    for part in [
        "Known failures: 4 (4 tests)",
        "FAIL  [app] a.test.mjs",
        "Not shown: 3 more known failures (3 tests).",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(!text.contains("d.test.mjs"), "{text}");
    report
}

fn late(t: &Tree, session: &str) -> Tree {
    Tree {
        root: t.root.clone(),
        home: t.home.clone(),
        id: t.id.clone(),
        session: session.into(),
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_that_the_start_only_counted_is_told_like_one_that_it_kept() {
    let (f, t) = beside_failures();
    let s = late(&t, "late");
    let report = started(&f, &s, "late");
    s.accept(&f, &prompt("late"), report);
    s.silent(&f);
    // The first is in the record, the last is only counted.
    for name in ["a.test.mjs", "d.test.mjs"] {
        s.force(&f, name);
        s.settled(&f, name, "fail");
        s.silent(&f);
    }
    for (fail, change) in [(false, FIXED), (true, FAILED)] {
        all(&f, &s, &FILES, fail, change);
        let text = s.batch(&f).unwrap().unwrap();
        for name in FILES {
            assert!(text.contains(&format!("[app] {name}")), "{name}: {text}");
        }
        assert!(text.contains(change), "{text}");
        s.silent(&f);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn two_starts_at_once_are_both_told_and_a_lost_start_is_told_again() {
    let (f, t) = beside_failures();
    let both = Barrier::new(2);
    thread::scope(|scope| {
        for session in ["one", "two"] {
            let (f, t, both) = (&f, late(&t, session), &both);
            scope.spawn(move || {
                both.wait();
                started(f, &t, session);
                // No verdict: its hook was cut before it wrote the answer.
                let report = started(f, &t, session);
                t.accept(f, &prompt(session), report);
                t.silent(f);
            });
        }
    });
}
