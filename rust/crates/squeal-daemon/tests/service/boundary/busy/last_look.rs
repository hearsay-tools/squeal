//! 032-1044: the hook of an edit has read its news, and the engine cannot say
//! at the last comparison whether it still holds: a run has not settled, and
//! another edit is not published. The seam is the moment before that comparison.
use super::super::settling::tree::*;
use super::super::told::{all, fails};
use super::*;
use crate::registration::BEFORE_CONFIRM;

const A: &str = "a.test.mjs";
const B: &str = "b.test.mjs";
const C: &str = "c.test.mjs";
const UNCONFIRMED: &str = "workspace not confirmed.";

type News = Result<Option<String>, Refusal>;

fn after_an_edit(t: &Tree) -> Hook {
    let tool = Event::PostToolBatch { edited: true };
    let mut hook = event(Harness::ClaudeCode, "main", None, tool);
    hook.session = t.session.as_str().into();
    hook
}

/// What the hook of an edit told, and the agent took.
fn edited(f: &Fixture, t: &Tree) -> News {
    let hook = after_an_edit(t);
    let request = Request::Hook {
        registration: t.id.clone(),
        root: t.root.clone(),
        hook: Hook::decode(&hook.encode().unwrap()).unwrap(),
    };
    // Not the time of a hook: a run starts beside it.
    let reply = f.service.dispatch(request, end())?;
    let Reply::Answer { answer, report, .. } = Reply::decode(&reply).unwrap() else {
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

/// `hooks` at once, each with `during` before its last comparison, which runs
/// once all of them have read. With the lines of each in the log.
fn beside(f: &Fixture, hooks: &[&Tree], during: impl FnOnce()) -> Vec<(News, Vec<String>)> {
    thread::scope(|scope| {
        let mut held = Vec::new();
        for t in hooks {
            let (reached, reaches) = mpsc::channel();
            let (go, gone) = mpsc::channel::<()>();
            let hook = scope.spawn(move || {
                BEFORE_CONFIRM.set(Some(Box::new(move || {
                    reached.send(()).unwrap();
                    gone.recv().unwrap();
                })));
                let news = edited(f, t);
                // One that ended before its comparison ends the wait for it.
                BEFORE_CONFIRM.take();
                (news, logged())
            });
            // The engine compares for one hook at a time, and refuses the next.
            if reaches.recv().is_err() {
                panic!("no last comparison: {:?}", hook.join().unwrap());
            }
            held.push((go, hook));
        }
        during();
        for (go, _) in &held {
            go.send(()).unwrap();
        }
        held.into_iter().map(|(_, h)| h.join().unwrap()).collect()
    })
}

/// From here on the engine refuses at once: `b` runs and does not settle, and
/// `name` has a text that no publication has.
fn refuses(f: &Fixture, t: &Tree, name: &str) {
    t.window(f, B);
    t.stands(f);
    fs::write(t.root.join(name), format!("{PASS}// newer")).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_is_told_by_the_hook_whose_last_comparison_has_no_answer() {
    // Of an older text than the file has: the message says so. It can say it of
    // the other too, whose key waits for the end of the listing.
    for (name, now) in [(C, "pass"), (A, "fail")] {
        let (f, t) = start(peer_config());
        t.edit(&f, A, "broken", "fail");
        let mut heard = beside(&f, &[&t], || refuses(&f, &t, name));
        let (news, lines) = heard.remove(0);
        let text = told(news, FAILED, A);
        assert!(text.contains(UNCONFIRMED), "{text}");
        assert!(text.contains(", stale") || name != A, "{text}");
        assert_eq!(lines, [""; 0]);
        assert_eq!(edited(&f, &t), Ok(None));
        // Nor again when the engine confirms it.
        t.release("testFiles");
        t.settled(&f, B, "pass");
        t.settled(&f, name, now);
        t.silent(&f);
    }
}

/// Two sessions at once: each of them hears it, and hears it once.
#[test]
#[ignore = "requires paired Node executables"]
fn two_sessions_whose_last_comparisons_have_no_answer_hear_it_once_each() {
    let (f, s) = start(peer_config());
    let t = Tree {
        root: s.root.clone(),
        home: s.home.clone(),
        id: s.id.clone(),
        session: "other".into(),
    };
    t.introduce(&f);
    s.edit(&f, A, "broken", "fail");
    for (news, _) in beside(&f, &[&s, &t], || refuses(&f, &s, C)) {
        told(news, FAILED, A);
    }
    for t in [&s, &t] {
        assert_eq!(edited(&f, t), Ok(None));
    }
    s.release("testFiles");
    for name in [B, C] {
        s.settled(&f, name, "pass");
    }
    s.silent(&f);
    t.silent(&f);
}

/// A second hook of the same session comes while the first one waits.
#[test]
#[ignore = "requires paired Node executables"]
fn two_hooks_of_one_session_tell_it_once() {
    let (f, t) = start(peer_config());
    t.edit(&f, A, "broken", "fail");
    let mut second = None;
    let mut heard = beside(&f, &[&t], || {
        refuses(&f, &t, C);
        second = Some(edited(&f, &t));
    });
    let news = [heard.remove(0).0, second.unwrap()];
    let texts = news.iter().filter_map(|n| n.as_ref().ok()?.as_ref());
    assert_eq!(texts.filter(|t| t.contains(FAILED)).count(), 1, "{news:?}");
    assert_eq!(edited(&f, &t), Ok(None));
    t.release("testFiles");
    for name in [B, C] {
        t.settled(&f, name, "pass");
    }
    t.silent(&f);
}

/// The fix beside the failure has a newer text now, so nothing confirms it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_that_nothing_confirms_is_not_told_beside_the_failure() {
    let (f, t) = start(peer_config());
    let d = "d.test.mjs";
    all(&f, &t, &[A, d], false, "listed");
    all(&f, &t, &[A], true, "broken");
    told(t.held_batch(&f), FAILED, A);
    fails(&t, &[d]);
    for name in [A, d] {
        fs::write(t.root.join(name), format!("{PASS}// after")).unwrap();
    }
    t.settled(&f, A, "pass");
    t.settled(&f, d, "fail");
    // It can still have the second edit to take in, and then tells the record.
    wait(|| t.handle(&f).fresh(end()).is_ok());
    let mut heard = beside(&f, &[&t], || refuses(&f, &t, A));
    let text = told(heard.remove(0).0, FAILED, d);
    assert!(!text.contains(FIXED), "{text}");
    t.release("testFiles");
    for name in [A, B] {
        t.settled(&f, name, "pass");
    }
    let text = told(t.held_batch(&f), FIXED, A);
    assert!(!text.contains(FAILED), "{text}");
    t.silent(&f);
}

/// The answer before the read said that the result of `a` no longer counts. The
/// record does not say so, and is not told instead (032-998).
#[test]
#[ignore = "requires paired Node executables"]
fn a_file_that_grew_is_not_told_from_the_record() {
    let (f, first) = start(peer_config());
    let t = first.second(&f);
    let d = "d.test.mjs";
    all(&f, &t, &[B, d], false, "listed");
    t.silent(&f);
    all(&f, &t, &[A, d], true, "broken");
    // Both runs have to end first: the listing after a run is another one.
    for name in [A, d] {
        t.settled(&f, name, "fail");
    }
    t.hold("testFiles");
    let before = t.held("testFiles");
    growth::reads(&f, &first, A, r#"{"paths":["tracked"]}"#);
    wait(|| t.held("testFiles") > before);
    t.stands(&f);
    let mut heard = beside(&f, &[&t], || {
        fs::write(t.root.join(C), format!("{PASS}// newer")).unwrap();
    });
    assert_eq!(heard.remove(0).0, Err(Refusal::Busy));
    fails(&t, &[A, d]);
    t.release("testFiles");
    t.settled(&f, C, "pass");
    t.settled(&f, A, "fail");
    told(t.held_batch(&f), FAILED, "[app] a");
    t.silent(&f);
}
