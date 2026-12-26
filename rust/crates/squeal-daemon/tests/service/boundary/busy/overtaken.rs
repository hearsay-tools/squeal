//! 032-998: an agent that edits every few seconds. A result is saved while the
//! hook of an edit reads, so that read is dropped, and the next one meets an
//! engine that has another edit to publish. What is saved is still told.
use super::super::settling::tree::*;
use super::*;

const A: &str = "a.test.mjs";
const UNCONFIRMED: &str = "workspace not confirmed.";

/// The hook of an edit, with an `outcome` of `a` to tell. Its first read has
/// the answer of the engine when `a` runs again and ends the same. Before its
/// second read `edited` changes, beside a run that has not settled.
fn overtaken(f: &Fixture, t: &Tree, outcome: &str, edited: &str) -> (Option<String>, Vec<String>) {
    t.edit(f, A, &format!("{outcome} first"), outcome);
    let (reached, read) = mpsc::channel();
    let (go, released) = mpsc::channel::<()>();
    let mut hook = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::PostToolBatch { edited: true },
    );
    hook.session = t.session.as_str().into();
    let (reply, lines) = thread::scope(|s| {
        let hook = &hook;
        let asked = s.spawn(move || {
            crate::hook_read::BEFORE_FRESH.set(Some(Box::new(move || {
                reached.send(()).unwrap();
                released.recv().unwrap();
            })));
            // Not the time of a hook: two runs end beside it.
            let reply = call(f, &t.id, hook.clone());
            assert!(crate::hook_read::BEFORE_FRESH.take().is_none());
            (reply, logged())
        });
        read.recv().unwrap();
        t.edit(f, A, &format!("{outcome} again"), outcome);
        let before = t.held("testFiles");
        t.hold("testFiles");
        t.force(f, "b.test.mjs");
        wait(|| t.held("testFiles") > before);
        t.stands(f);
        fs::write(t.root.join(edited), format!("{PASS}// newer")).unwrap();
        go.send(()).unwrap();
        asked.join().unwrap()
    });
    let text = match reply.unwrap() {
        Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        } => {
            t.accept(f, &hook, report);
            Some(text.as_str().unwrap().into())
        }
        _ => None,
    };
    (text, lines)
}

/// `edited` ends with `outcome` once the engine works again.
fn released(f: &Fixture, t: &Tree, edited: &str, outcome: &str) {
    t.release("testFiles");
    t.settled(f, "b.test.mjs", "pass");
    t.settled(f, edited, outcome);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_saved_during_the_read_is_told_beside_a_busy_engine() {
    // Of an older text than the file has: the message says so.
    for (edited, now) in [("c.test.mjs", "pass"), (A, "fail")] {
        let (f, t) = start(peer_config());
        let (text, lines) = overtaken(&f, &t, "fail", edited);
        let text = text.expect("the failure");
        assert!(text.contains(FAILED) && text.contains(A), "{text}");
        assert!(text.contains(UNCONFIRMED), "{text}");
        assert!(text.contains(", stale") || edited != A, "{text}");
        assert_eq!(lines, [""; 0]);
        t.silent(&f);
        // Nor again when the engine confirms it.
        released(&f, &t, edited, now);
        t.silent(&f);
    }
}

/// While the engine lists again no file has a key, so nothing proves a fix.
#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_saved_during_the_read_waits_for_its_proof_and_is_told_once() {
    for edited in ["c.test.mjs", A] {
        let (f, t) = start(peer_config());
        t.edit(&f, A, "broken", "fail");
        told(t.batch(&f), FAILED, A);
        let (text, lines) = overtaken(&f, &t, "pass", edited);
        assert_eq!(text, None);
        assert!(lines[0].contains("held back a.test.mjs"), "{lines:?}");
        released(&f, &t, edited, "pass");
        told(t.batch(&f), FIXED, A);
        t.silent(&f);
    }
}
