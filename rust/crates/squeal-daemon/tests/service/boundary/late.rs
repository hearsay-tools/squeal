//! 032-624: a tool hook with nothing to tell and nothing to mark does not wait
//! for the store's writer. An edit holds it for longer than most hooks live.
use super::first_pass::{marked, quiet};
use super::settling::tree::*;
use super::told::{all, beside_at, fails, stop};
use super::*;
use std::sync::{Mutex, mpsc};

const B: &str = "b.test.mjs";
const ENTRY_B: &str = "  [app] b.test.mjs";

/// Another worktree's write, which holds the store until this is dropped.
struct Held(Option<mpsc::Sender<()>>);

impl Held {
    fn new(f: &Fixture) -> Self {
        let (go, gone) = mpsc::channel::<()>();
        let (entered, begun) = mpsc::channel();
        let gone = Mutex::new(gone);
        let job = Job::new("other", Priority::Edit, move |_| {
            entered.send(()).unwrap();
            let _ = gone.lock().unwrap().recv();
            Ok(())
        });
        let writer = f.writers.as_ref().unwrap().writer(StoreKind::Main);
        drop(writer.submit(job).unwrap());
        begun.recv().unwrap();
        Self(Some(go))
    }

    /// Lets go, and waits for all that was queued behind it.
    fn release(mut self, f: &Fixture, t: &Tree) {
        self.0.take();
        flush(f, t);
    }
}

pub(super) fn flush(f: &Fixture, t: &Tree) {
    let id = squeal_store::layout::worktree_id_of_real_path(t.root.to_str().unwrap());
    let writer = f.writers.as_ref().unwrap().writer(StoreKind::Main);
    let done = writer.fence(&id).unwrap().wait_until(end());
    assert!(matches!(done, writer::Completion::Committed(())));
}

/// The end of the turn, as a waiter for the next one reads it, and its number.
fn turn(f: &Fixture, t: &Tree) -> (bool, u64) {
    let id = squeal_store::layout::worktree_id_of_real_path(t.root.to_str().unwrap());
    let key = Key::new(&id, &t.session, "main").unwrap();
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        let c = key.resolve(tx)?.unwrap();
        Ok((
            c.turn(tx)?.idle.is_some(),
            c.turn_stamp(tx)?.stamp(None).turn,
        ))
    })
    .unwrap()
}

fn seen(f: &Fixture, t: &Tree) -> i64 {
    marked(f, t).2
}

/// Another session of the same worktree.
pub(super) fn other(f: &Fixture, t: &Tree) -> Tree {
    let other = Tree {
        root: t.root.clone(),
        home: t.home.clone(),
        id: t.id.clone(),
        session: "other".into(),
    };
    other.introduce(f);
    other
}

/// `t` has begun its turn and heard of all there is.
fn begun() -> (Fixture, Tree) {
    let (f, t) = start(peer_config());
    all(&f, &t, &[B], false, "listed");
    t.silent(&f);
    flush(&f, &t);
    (f, t)
}

#[test]
#[ignore = "requires paired Node executables"]
fn quiet_hooks_of_two_sessions_answer_while_the_store_is_held() {
    let (f, t) = begun();
    let other = other(&f, &t);
    other.silent(&f);
    flush(&f, &t);
    let before = [&t, &other].map(|t| (seen(&f, t), turn(&f, t)));
    let held = Held::new(&f);
    // Each would else wait for its own end. The next hook of the same session
    // finds the write of the one before still queued.
    for _ in 0..3 {
        t.silent(&f);
        other.silent(&f);
    }
    assert_eq!([&t, &other].map(|t| seen(&f, t)), before.map(|b| b.0));
    held.release(&f, &t);
    for (t, (contact, before)) in [&t, &other].into_iter().zip(before) {
        assert!(seen(&f, t) > contact);
        assert_eq!(turn(&f, t), before);
    }
    // And the next one after it stores its own again.
    let contact = seen(&f, &t);
    std::thread::sleep(Duration::from_millis(2));
    t.silent(&f);
    flush(&f, &t);
    assert!(seen(&f, &t) > contact);
}

/// The hook before an edit, which has no failure to tell (032-634).
fn before_an_edit(f: &Fixture, t: &Tree) {
    let tool = Event::Before {
        tool: "Edit".into(),
        command: None,
        cwd: "/".into(),
        stays: false,
    };
    let mut hook = event(Harness::ClaudeCode, "main", None, tool);
    hook.session = t.session.as_str().into();
    let reply = t.hook(f, &hook).unwrap();
    let silent = matches!(
        reply,
        Reply::Answer {
            answer: Answer::Silent,
            report: None,
            ..
        }
    );
    assert!(silent);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_begins_while_the_store_is_held() {
    let (f, t) = begun();
    let (contact, turn_before) = (seen(&f, &t), turn(&f, &t));
    let held = Held::new(&f);
    for _ in 0..3 {
        before_an_edit(&f, &t);
    }
    assert_eq!(seen(&f, &t), contact);
    held.release(&f, &t);
    assert!(seen(&f, &t) > contact);
    assert_eq!(turn(&f, &t), turn_before);
}

/// As after a tool: what a later hook or a waiter reads is stored first.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_that_begins_a_turn_has_stored_it() {
    let (f, t) = begun();
    assert_eq!(stop(&f, &t), None);
    let ended = turn(&f, &t);
    assert!(ended.0);
    let held = Held::new(&f);
    thread::scope(|scope| {
        let first = scope.spawn(|| {
            before_an_edit(&f, &t);
            turn(&f, &t)
        });
        thread::sleep(Duration::from_millis(300));
        held.release(&f, &t);
        assert_eq!(first.join().unwrap(), (false, ended.1 + 1));
    });
}

/// The contact of the first hook is queued before the vote of the second.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_after_a_late_contact_is_told_once() {
    let (f, t) = begun();
    let mut held = None;
    let (news, looks) = beside_at(&f, &t, true, || {
        fails(&t, &[B]);
        t.force(&f, B);
        t.settled(&f, B, "fail");
        held = Some(Held::new(&f));
    });
    assert_eq!((news, looks), (Ok(None), 0));
    let text = thread::scope(|scope| {
        let next = scope.spawn(|| t.batch(&f));
        // Its vote waits behind both.
        thread::sleep(Duration::from_millis(300));
        held.unwrap().release(&f, &t);
        told(next.join().unwrap(), FAILED, ENTRY_B)
    });
    assert_eq!(text.matches(ENTRY_B).count(), 1, "{text}");
    t.silent(&f);
    t.silent(&f);
}

/// A Stop that comes before the contact is stored ends the turn, and the
/// contact does not begin another. A failure after it is told once.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_before_the_late_contact_still_ends_the_turn() {
    let (f, t) = begun();
    let before = turn(&f, &t);
    assert!(!before.0);
    let held = Held::new(&f);
    t.silent(&f);
    thread::scope(|scope| {
        let ends = scope.spawn(|| stop(&f, &t));
        thread::sleep(Duration::from_millis(300));
        held.release(&f, &t);
        assert_eq!(ends.join().unwrap(), None);
    });
    flush(&f, &t);
    assert!(turn(&f, &t).0);
    all(&f, &t, &[B], true, "broken");
    told(t.batch(&f), FAILED, ENTRY_B);
    t.silent(&f);
}

/// Else the session stays idle, and the waiter of its ended turn speaks for it
/// while the agent works.
#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_that_begins_a_turn_has_stored_it_when_it_answers() {
    let (f, t) = begun();
    assert_eq!(stop(&f, &t), None);
    let ended = turn(&f, &t);
    assert!(ended.0);
    let held = Held::new(&f);
    thread::scope(|scope| {
        let first = scope.spawn(|| {
            let news = t.batch(&f);
            (news, turn(&f, &t))
        });
        thread::sleep(Duration::from_millis(300));
        held.release(&f, &t);
        let (news, turn) = first.join().unwrap();
        assert_eq!((news, turn), (Ok(None), (false, ended.1 + 1)));
    });
}

/// A mark is compared by the vote of the next message. One that came between
/// its read and its vote would make it tell the same failure again.
#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_that_marks_a_first_pass_has_stored_it_when_it_answers() {
    let (f, t) = start(peer_config());
    all(&f, &t, &[B], false, "listed");
    thread::scope(|scope| {
        let (f, t) = (&f, &t);
        quiet(f, t, || {
            let held = Held::new(f);
            scope.spawn(move || {
                thread::sleep(Duration::from_millis(300));
                held.release(f, t);
            });
        });
        let (mark, born, _) = marked(f, t);
        assert_eq!(mark, born);
    });
}

/// Its session is over when the store gets to the contact, by a job that was
/// queued before it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_late_contact_brings_no_session_back() {
    let (f, t) = begun();
    let held = Held::new(&f);
    let writer = f.writers.as_ref().unwrap().writer(StoreKind::Main);
    let gone = Job::new("other", Priority::Edit, |tx| {
        tx.execute("DELETE FROM consumers WHERE session_id='s'", [])
    });
    drop(writer.submit(gone).unwrap());
    t.silent(&f);
    held.release(&f, &t);
    let left = writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        let sql = "SELECT count(*) FROM consumers WHERE session_id='s'";
        tx.query_row(sql, [], |r| r.get::<_, i64>(0))
    });
    assert_eq!(left.unwrap(), 0);
}

#[path = "late_bookkeeping.rs"]
mod bookkeeping;

#[test]
#[ignore = "requires paired Node executables"]
fn review1176_late_note_and_an_accepted_recovery() {
    let (f, t) = begun();
    t.edit(&f, B, "broken", "fail");
    told(t.batch(&f), FAILED, B);
    t.edit(&f, B, "fixed", "pass");
    flush(&f, &t);
    let held = Held::new(&f);
    let at = Instant::now();
    before_an_edit(&f, &t);
    let mut hook = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::PostToolBatch { edited: true },
    );
    hook.session = t.session.as_str().into();
    let reply = t.hook(&f, &hook).unwrap();
    eprintln!(
        "SEAM first after {:?}: {}",
        at.elapsed(),
        squeal_json::to_string(&reply.encode().unwrap())
    );
    let Reply::Answer {
        report: Some(report),
        answer: Answer::Context(text),
        ..
    } = reply
    else {
        panic!("missing recovery")
    };
    assert!(text.as_str().unwrap().contains(FIXED));
    let vote = Hook {
        action: Action::Verdict {
            report,
            accepted: true,
        },
        ..hook
    };
    let accepted = thread::scope(|s| {
        let voter = s.spawn(|| t.hook(&f, &vote));
        thread::sleep(Duration::from_millis(500).saturating_sub(at.elapsed()));
        held.release(&f, &t);
        voter.join().unwrap()
    });
    let next = t.batch(&f);
    eprintln!(
        "SEAM positive vote err {:?}, next {:?}",
        accepted.as_ref().err(),
        next
    );
    assert!(
        !next.unwrap().unwrap_or_default().contains(FIXED),
        "duplicate recovery"
    );
    assert!(matches!(accepted.unwrap(), Reply::Verdict { .. }));
}
