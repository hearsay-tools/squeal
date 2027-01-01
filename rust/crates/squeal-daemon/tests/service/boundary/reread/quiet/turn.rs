//! 032-706: a new turn leaves the results that the hooks before it decoded.
use super::*;

const MAIN: &str = "s";
const PROMPT: Event = Event::Prompt { interactive: true };
const STOP: Event = Event::Stop {
    active: false,
    guarded: false,
};

/// The message of one hook of `session`, which arrives.
pub(in super::super) fn says(p: &Pair, session: &str, hook: Hook) -> Option<String> {
    let hook = Hook {
        session: session.into(),
        ..hook
    };
    let reply = p.here(&hook).unwrap();
    let Reply::Answer { answer, report, .. } = reply else {
        panic!("expected an answer")
    };
    if let Some(report) = report {
        vote(&p.f, &p.id, &hook, report, true);
    }
    match answer {
        Answer::Context(text) | Answer::Block(text) => Some(text.as_str().unwrap().into()),
        _ => None,
    }
}

fn at(p: &Pair, session: &str, now: Event) -> Option<String> {
    says(p, session, event(Harness::ClaudeCode, "main", None, now))
}

fn starts(p: &Pair, session: &str) -> String {
    let source = Some(squeal_json::JsString::from("startup"));
    let origin = Origin::Start {
        source: source.clone(),
    };
    let opened = disposition_in(&p.f, Harness::ClaudeCode, (session, "main"), origin);
    let LifecycleReply::Opened(g) = opened.unwrap() else {
        panic!("expected open")
    };
    let start = Event::Start { source };
    says(
        p,
        session,
        event(Harness::ClaudeCode, "main", Some(g), start),
    )
    .unwrap()
}

fn regressions(text: Option<String>) -> usize {
    text.map_or(0, |t| t.matches("PASS -> FAIL").count())
}

/// A turn without news, whose results are decoded then.
fn decoded() -> Pair {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    at(&p, MAIN, PROMPT);
    assert_eq!(at(&p, MAIN, STOP), None);
    p
}

/// Each prompt and each end of a turn dropped them, for every worktree of the
/// clone, so the Stop of every turn read all results again.
#[test]
#[ignore = "requires paired Node executables"]
fn the_stop_of_a_later_turn_decodes_no_result() {
    let p = decoded();
    for turn in 0..3 {
        FETCHED.take();
        assert_eq!(at(&p, MAIN, PROMPT), None);
        assert_eq!(at(&p, MAIN, STOP), None);
        assert_eq!(FETCHED.take(), 0, "turn {turn}");
    }
    // What a run stores in the turn is read and told, once.
    at(&p, MAIN, PROMPT);
    run(&p.f, &p.id, &again());
    assert_eq!(regressions(at(&p, MAIN, STOP)), 1);
    p.silent();
}

/// What one session was told is not what the other was.
#[test]
#[ignore = "requires paired Node executables"]
fn each_of_two_sessions_is_told_once_whatever_the_other_decoded() {
    let p = decoded();
    starts(&p, "t");
    run(&p.f, &p.id, &again());
    assert_eq!(regressions(at(&p, MAIN, PROMPT)), 1);
    assert_eq!(at(&p, MAIN, STOP), None);
    assert_eq!(regressions(at(&p, "t", PROMPT)), 1);
    for session in ["t", MAIN] {
        assert_eq!(at(&p, session, PROMPT), None, "{session}");
        assert_eq!(at(&p, session, STOP), None, "{session}");
    }
}

/// Only when it was first seen stays from before: what changed since then.
fn without_changes(text: &str) -> String {
    let lines = text
        .lines()
        .filter(|l| !l.contains("since this session started"));
    lines.collect::<Vec<_>>().join("\n")
}

/// A session that starts again knows as little as a new one.
#[test]
#[ignore = "requires paired Node executables"]
fn a_session_that_starts_again_is_told_what_a_new_one_is_told() {
    let p = decoded();
    run(&p.f, &p.id, &again());
    assert_eq!(regressions(at(&p, MAIN, PROMPT)), 1);
    assert_eq!(at(&p, MAIN, STOP), None);
    let reset = starts(&p, MAIN);
    let new = starts(&p, "new");
    assert!(new.contains("x.test.mjs > works"), "{new}");
    assert_eq!(without_changes(&reset), without_changes(&new));
    run(&p.f, &p.id, PASS);
    for session in [MAIN, "new"] {
        let told = at(&p, session, STOP).expect("the fix");
        assert_eq!(told.matches("FAIL -> PASS").count(), 1, "{told}");
        assert_eq!(at(&p, session, STOP), None, "{session}");
    }
}

/// Another process writes the store between two turns.
#[test]
#[ignore = "requires paired Node executables"]
fn a_later_turn_reads_what_another_process_wrote() {
    let p = decoded();
    starts(&p, "t");
    run(&p.f, &p.id, &again());
    for session in [MAIN, "t"] {
        assert_eq!(regressions(at(&p, session, PROMPT)), 1, "{session}");
        assert_eq!(at(&p, session, STOP), None, "{session}");
    }
    let path = p.f.service.scratch.database(StoreKind::Main).unwrap();
    let other = rusqlite::Connection::open(path).unwrap();
    other.busy_timeout(Duration::from_secs(5)).unwrap();
    let sql = "UPDATE consumer_views SET outcome='pass' WHERE session_id='t' AND outcome='fail'";
    assert_eq!(other.execute(sql, []).unwrap(), 1);
    FETCHED.take();
    assert_eq!(regressions(at(&p, "t", STOP)), 1);
    assert!(FETCHED.take() > 0);
    for session in ["t", MAIN] {
        assert_eq!(at(&p, session, STOP), None, "{session}");
    }
}
