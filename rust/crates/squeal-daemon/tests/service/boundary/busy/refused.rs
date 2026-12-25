//! 032-669: the engine answers at once that it cannot say now. A run is open
//! and an edit is not published. That is no answer, so the hook tells what is
//! recorded. The scripted lane keeps the run open until the test ends it.
use super::super::settling::tree::*;
use super::*;

const A: &str = "a.test.mjs";
const UNCONFIRMED: &str = "workspace not confirmed.";

/// `a` runs to `outcome`, untold. Then `b` runs and does not settle, and
/// `edited` has a change that the engine has not published.
fn refusing(f: &Fixture, t: &Tree, outcome: &str, edited: &str) {
    t.edit(f, A, outcome, outcome);
    t.window(f, "b.test.mjs");
    t.stands(f);
    fs::write(t.root.join(edited), format!("{PASS}// newer")).unwrap();
    logged();
}

fn released(f: &Fixture, t: &Tree) {
    t.release("testFiles");
    for name in ["b.test.mjs", "c.test.mjs"] {
        t.settled(f, name, "pass");
    }
}

/// Each session hears it from its first hook, and once.
#[test]
#[ignore = "requires paired Node executables"]
fn a_refusing_engine_costs_no_failure() {
    let (f, s) = start(peer_config());
    let t = Tree {
        root: s.root.clone(),
        home: s.home.clone(),
        id: s.id.clone(),
        session: "other".into(),
    };
    t.introduce(&f);
    refusing(&f, &s, "fail", "c.test.mjs");
    for t in [&s, &t] {
        let text = told(t.batch(&f), FAILED, A);
        assert!(text.contains(UNCONFIRMED), "{text}");
        t.silent(&f);
    }
    assert_eq!(logged(), [""; 0]);
    released(&f, &s);
    s.silent(&f);
    t.silent(&f);
}

/// The engine answers again after the read of that hook, before it settles.
#[test]
#[ignore = "requires paired Node executables"]
fn an_engine_that_answers_a_moment_later_repeats_nothing() {
    let (f, t) = start(peer_config());
    refusing(&f, &t, "fail", "c.test.mjs");
    let (handle, hold) = (t.handle(&f), t.home.join("hold-testFiles"));
    crate::hook_read::AFTER_UNANSWERED.set(Some(Box::new(move || {
        fs::remove_file(hold).unwrap();
        wait(|| handle.fresh(end()).is_ok());
    })));
    let tool = Event::PostToolBatch { edited: false };
    let hook = event(Harness::ClaudeCode, "main", None, tool);
    // Not the time of a hook: a slow machine needs longer to list.
    let reply = call(&f, &t.id, hook.clone()).unwrap();
    let Reply::Answer {
        report: Some(report),
        answer: Answer::Context(text),
        ..
    } = reply
    else {
        panic!("the recorded failure")
    };
    told(Ok(Some(text.as_str().unwrap().into())), FAILED, A);
    t.accept(&f, &hook, report);
    for name in ["b.test.mjs", "c.test.mjs"] {
        t.settled(&f, name, "pass");
    }
    t.silent(&f);
}

/// It answers only at the end of its listing. A hook that asked would wait here
/// for 6.5 s.
#[test]
#[ignore = "requires paired Node executables"]
fn an_engine_that_is_not_ready_is_not_waited_for() {
    let (f, t) = start(peer_config());
    refusing(&f, &t, "fail", "c.test.mjs");
    let handle = t.handle(&f);
    assert!(handle.fresh(end()).is_err());
    wait(|| handle.last().is_ok_and(|o| !o.ready && !o.stands));
    let tool = Event::PostToolBatch { edited: true };
    let began = Instant::now();
    let reply = call(&f, &t.id, event(Harness::ClaudeCode, "main", None, tool));
    let told = matches!(
        reply,
        Ok(Reply::Answer {
            report: Some(_),
            ..
        })
    );
    assert!(told && began.elapsed() < Duration::from_secs(3));
}

/// The fix of a file that changed since is not told, and no fix is lost.
#[test]
#[ignore = "requires paired Node executables"]
fn a_refusing_engine_tells_no_fix_of_a_changed_file() {
    let (f, t) = start(peer_config());
    t.edit(&f, A, "broken", "fail");
    told(t.batch(&f), FAILED, A);
    refusing(&f, &t, "pass", A);
    t.silent(&f);
    let line = logged().pop().expect("a line");
    assert!(line.contains("held back a.test.mjs"), "{line}");
    t.release("testFiles");
    t.settled(&f, A, "pass");
    told(t.batch(&f), FIXED, A);
    t.silent(&f);
}

/// A Stop does not take the refusal for an answer. It waits while work is
/// open and ends when there is none. It tells what no hook has told.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_does_not_end_on_a_refusal() {
    for (outcome, hooks) in [("fail", 1), ("fail", 0), ("pass", 1)] {
        let (f, t) = start(peer_config());
        let config = t.root.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap();
        let required = text.replace(r#""at":"edit""#, r#""at":"stop""#);
        assert_ne!(text, required);
        fs::write(config, required).unwrap();
        refusing(&f, &t, outcome, "c.test.mjs");
        for _ in 0..hooks {
            assert_eq!(t.batch(&f).unwrap().is_some(), outcome == "fail");
        }
        let at_end = Event::Stop {
            active: false,
            guarded: false,
        };
        let hook = event(Harness::ClaudeCode, "main", None, at_end);
        let mut last = t.hook(&f, &hook);
        assert!(matches!(last, Ok(Reply::Pending { .. })), "{outcome}");
        released(&f, &t);
        // As the client asks: the same Stop again.
        while let Ok(Reply::Pending { wait, retry_ms }) = last {
            thread::sleep(Duration::from_millis(retry_ms.into()));
            let action = Action::Poll(wait);
            last = t.hook(
                &f,
                &Hook {
                    action,
                    ..hook.clone()
                },
            );
        }
        let text = match last {
            Ok(Reply::Answer { answer, .. }) => match answer {
                Answer::Silent => None,
                Answer::Context(text) | Answer::Block(text) => Some(text),
                _ => panic!("an unknown answer"),
            },
            other => panic!("the end of the turn, {outcome}: {:?}", other.err()),
        };
        let text = text.as_ref().and_then(|t| t.as_str());
        let tells = text.is_some_and(|t| t.contains(FAILED));
        assert_eq!(tells, outcome == "fail" && hooks == 0, "{text:?}");
    }
}
