//! 032-1232: one start of a session, and what crosses it. The table is in
//! `docs/specifications/032-rust-core/tasks/032-1232.md`.
use super::*;
use rusqlite::Connection;
use std::sync::Arc;

/// What the daemon knew of the session as its start began.
#[derive(Clone, Copy, Debug)]
enum Before {
    Nothing,
    /// Registered, by a start or by a prompt after it.
    Runs(&'static str),
    /// Once registered, and ended.
    Ended,
}
const BEFORE: [Before; 5] = [
    Before::Nothing,
    Before::Runs("reload"),
    Before::Runs("compact"),
    Before::Runs("resume"),
    Before::Ended,
];

/// What comes while the daemon has one question of the start.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Meanwhile {
    Nothing,
    End,
    LateEnd,
    EndAndStart,
    Start,
    /// Another session of this worktree starts and ends.
    Other,
    /// The daemon forgets what a killed process left.
    Sweep,
}

fn event(r: &Repo, name: &str, session: &str, source: &str) {
    let mut hook = hook(r, &r.root, name);
    let event = match name {
        "session-end" => "SessionEnd",
        "session-start" => "SessionStart",
        "post-tool-batch" => "PostToolBatch",
        _ => {
            // A prompt that a person typed.
            hook.env("CLAUDE_CODE_SESSION_ATTENDED", "1");
            "UserPromptSubmit"
        }
    };
    sent_from(hook, &r.root, session, event, source);
}

/// The last registration or end in this clone.
fn mark(db: &Connection) -> String {
    let last = "SELECT group_concat(value) FROM meta WHERE key GLOB 'dev.consumer-replacement:*'";
    db.query_row(last, [], |r| r.get::<_, Option<String>>(0))
        .unwrap()
        .unwrap_or_default()
}

/// One start. The daemon answers its question `step` as `instead` says, and
/// `meanwhile` comes just before the question `at`. Whether it asked `step`,
/// and whether it asked `at`.
fn crossed(
    r: &Arc<Repo>,
    before: Before,
    (step, instead): (usize, Option<(&'static str, Instead)>),
    (at, meanwhile): (usize, Meanwhile),
) -> (bool, bool) {
    let kind = instead.map(|(name, _)| name);
    let case = format!("{before:?}, {kind:?} at {step}, {meanwhile:?} at {at}");
    let session = case.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    let mut source = "startup";
    match before {
        Before::Nothing => (),
        Before::Runs(next) => {
            source = next;
            event(r, "session-start", &session, "startup");
        }
        Before::Ended => {
            source = "resume";
            event(r, "session-start", &session, "startup");
            event(r, "session-end", &session, "startup");
        }
    }
    let seen = Arc::new(Mutex::new(None));
    let outer = r;
    let relay = {
        let (r, session, seen) = (r.clone(), session.clone(), seen.clone());
        Relay::replying(outer, move |_, earlier| {
            if earlier.len() == at {
                match meanwhile {
                    Meanwhile::Nothing => (),
                    Meanwhile::End | Meanwhile::LateEnd => {
                        event(&r, "session-end", &session, source)
                    }
                    Meanwhile::EndAndStart => {
                        event(&r, "session-end", &session, source);
                        event(&r, "session-start", &session, "resume");
                    }
                    Meanwhile::Start => event(&r, "session-start", &session, "resume"),
                    Meanwhile::Other => {
                        let other = format!("{session}-other");
                        event(&r, "session-start", &other, "startup");
                        event(&r, "session-end", &other, "startup");
                    }
                    // Never one that was made a moment ago.
                    Meanwhile::Sweep if earlier.iter().any(|c| c.tag == OPEN) => (),
                    Meanwhile::Sweep => {
                        let sweep = "DELETE FROM consumers WHERE session_id=?";
                        r.store().execute(sweep, [&session]).unwrap();
                    }
                }
                *seen.lock().unwrap() = Some(mark(&r.store()));
                if meanwhile == Meanwhile::LateEnd {
                    std::thread::sleep(Duration::from_millis(600));
                }
            }
            (earlier.len() == step).then_some(instead?.1)
        })
    };
    let mut start = hook(r, &r.root, "session-start");
    start.env("XDG_RUNTIME_DIR", relay.runtime());
    let out = sent_from(start, &r.root, &session, "SessionStart", source);
    relay.drain();
    let text = String::from_utf8(out.stdout).unwrap();
    let why = String::from_utf8(out.stderr).unwrap();
    let db = r.store();
    let registered = || -> i64 {
        let count = "SELECT count(*) FROM consumers WHERE session_id=?";
        db.query_row(count, [&session], |r| r.get(0)).unwrap()
    };
    let rows = registered();
    let case = format!(
        "{case}: {rows} registered, {text:?} {why:?} {}",
        relay.timeline()
    );
    let seen = seen.lock().unwrap().clone();
    let asked = relay.calls().len() > step;
    let Some(seen) = seen else {
        return (asked, false);
    };
    let told = text.contains("SQUEAL · No results at this start");
    match meanwhile {
        Meanwhile::End | Meanwhile::LateEnd => {
            assert_eq!(rows, 0, "{case}");
            assert_eq!(mark(&db), seen, "opened after the end. {case}");
        }
        Meanwhile::EndAndStart => {
            assert_eq!(rows, 1, "{case}");
            assert_eq!(mark(&db), seen, "opened after a newer start. {case}");
        }
        // Whoever opened last, the session has results or hears why not.
        Meanwhile::Start => assert_eq!(rows, 1, "{case}"),
        // A compacted session goes on and hears nothing. Its next prompt or
        // tool call registers it.
        _ if source == "compact" && rows == 0 => {
            for next in ["user-prompt-submit", "post-tool-batch"] {
                db.execute("DELETE FROM consumers WHERE session_id=?", [&session])
                    .unwrap();
                event(r, next, &session, source);
                assert_eq!(registered(), 1, "not by its {next}. {case}");
            }
        }
        _ => assert!(rows == 1 || told, "{case}"),
    }
    event(r, "session-end", &session, source);
    (asked, true)
}

fn each_question(before: Before, instead: Option<(&'static str, Instead)>, meanwhile: Meanwhile) {
    let r = Arc::new(Repo::new());
    let mut daemon = r.start();
    r.run(&["status", "--wait", "20000"], 0);
    let mut most = 0;
    // At the refused question. An end also at each question after a refusal.
    for later in 0.. {
        let mut any = false;
        for step in 0.. {
            let (asked, met) = crossed(&r, before, (step, instead), (step + later, meanwhile));
            if !asked {
                break;
            }
            any |= met;
            most = most.max(step);
        }
        let on = matches!(instead, Some((_, Instead::Refuse(Refusal::Busy))));
        if !any || !on || meanwhile != Meanwhile::End {
            break;
        }
    }
    assert!(
        most >= 3,
        "a start asks at least four questions, not {most}"
    );
    r.stop();
    daemon.wait().unwrap();
}

fn all_at_once(kinds: &[Option<(&'static str, Instead)>], meanwhile: &[Meanwhile]) {
    let threads = if cfg!(target_os = "macos") { 2 } else { 4 };
    let cases = BEFORE.iter().flat_map(|&before| {
        let kinds = kinds.iter().copied();
        kinds.flat_map(move |kind| meanwhile.iter().map(move |&m| (before, kind, m)))
    });
    let cases = Mutex::new(cases.collect::<Vec<_>>());
    let failed = Mutex::new(vec![]);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let next = || cases.lock().unwrap().pop();
                while let Some((before, kind, meanwhile)) = next() {
                    let run = || each_question(before, kind, meanwhile);
                    if std::panic::catch_unwind(run).is_err() {
                        let kind = kind.map(|(name, _)| name);
                        let case = format!("{before:?}, {kind:?}, {meanwhile:?}");
                        failed.lock().unwrap().push(case);
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{failed:#?}");
}

/// Each question refused in each way, for each state before, with an end at
/// that question or at each one after it.
#[test]
fn no_start_opens_a_session_that_ended_since_it_began() {
    let mut kinds: Vec<_> = ONCE.into_iter().map(Some).collect();
    kinds.push(None);
    all_at_once(&kinds, &[Meanwhile::End]);
}

#[test]
fn no_start_opens_a_session_that_ended_long_before_the_refusal_came() {
    all_at_once(&[Some(ONCE[0]), Some(ONCE[4])], &[Meanwhile::LateEnd]);
}

#[test]
fn a_newer_start_after_the_end_keeps_its_registration() {
    all_at_once(
        &[Some(ONCE[0]), Some(ONCE[4]), None],
        &[Meanwhile::EndAndStart],
    );
}

#[test]
fn a_start_opens_whatever_else_comes_between() {
    use Meanwhile::{Nothing, Other, Start, Sweep};
    all_at_once(
        &[Some(ONCE[0]), Some(ONCE[4]), None],
        &[Nothing, Other, Start, Sweep],
    );
}
