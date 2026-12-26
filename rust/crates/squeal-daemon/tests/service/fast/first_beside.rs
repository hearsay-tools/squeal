//! 032-895: sessions that Squeal does not know stop at the same moment. The
//! first Stop of one registers it, which is no change of another session, and
//! the other waits for its turn instead of ending without its answer.
use super::policy::{block, delayed};
use super::*;
use crate::{
    hook_read::{BEFORE_FRESH, BEFORE_OPENING},
    lifecycle::PIN_WAIT,
};
use std::{rc::Rc, sync::mpsc::channel};

fn first(session: &str) -> Hook {
    let mut hook = delayed(false);
    hook.session = session.into();
    hook
}

/// Each session heard the block once, at once, and it counts as one hold.
fn held_once(c: &Case, session: &str, reply: Reply) {
    let (text, id) = block(reply);
    assert!(text.contains("sq run suite --wait"), "{text}");
    assert!(id.is_none());
    let wt = squeal_store::layout::worktree_id_of_real_path(c.f.settings.root.to_str().unwrap());
    let holds = writer::snapshot(&c.f.service.scratch, StoreKind::Main, |tx| {
        let pin = Key::new(&wt, session, "main")?.resolve(tx)?.unwrap();
        Ok(pin.turn(tx)?.holds)
    });
    assert_eq!(holds.unwrap(), 1, "{session}");
}

/// Runs `beside` when the first Stop of "s" starts its read.
fn stop_beside(c: &Case, beside: impl FnOnce() + 'static) -> Result<Reply, Refusal> {
    BEFORE_FRESH.set(Some(Box::new(beside)));
    let mut hook = first("s");
    hook.harness = c.who;
    let reply = call(&c.f, &c.id, hook);
    assert!(BEFORE_FRESH.take().is_none());
    PIN_WAIT.take();
    reply
}

#[test]
#[ignore = "requires paired Node executables"]
fn another_sessions_first_stop_during_the_read_does_not_cost_the_answer() {
    let c = Rc::new(Case::new(Harness::Codex, REQUIRED, RED));
    let other = c.clone();
    let reply = stop_beside(&c, move || {
        held_once(&other, "other", other.request(first("other")));
    });
    held_once(&c, "s", reply.unwrap());
}

/// The rule that stays: what opened this very session wins.
#[test]
#[ignore = "requires paired Node executables"]
fn the_same_sessions_first_stop_during_the_read_still_refuses() {
    let c = Rc::new(Case::new(Harness::Codex, REQUIRED, RED));
    let other = c.clone();
    let reply = stop_beside(&c, move || {
        held_once(&other, "s", other.request(first("s")));
    });
    assert!(reply.is_err());
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_first_stop_waits_for_the_opening_of_another_session() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    let (at_opening, opens) = channel();
    let (waits, waiting) = channel();
    thread::scope(|scope| {
        let other = scope.spawn(|| {
            BEFORE_OPENING.set(Some(Box::new(move || {
                at_opening.send(()).unwrap();
                // Closed without a signal when the Stop did not wait.
                let _ = waiting.recv();
            })));
            c.request(first("other"))
        });
        let reply = stop_beside(&c, move || {
            opens.recv().unwrap();
            PIN_WAIT.set(Some(waits));
        });
        held_once(&c, "other", other.join().unwrap());
        held_once(&c, "s", reply.unwrap());
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_first_stop_waits_while_another_session_starts() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    let registry = || c.f.service.registry.lock().unwrap();
    let (waits, waiting) = channel();
    registry().begin_change(end()).unwrap();
    thread::scope(|scope| {
        let release = || registry().release_change();
        scope.spawn(move || {
            let _ = waiting.recv();
            release();
        });
        let reply = stop_beside(&c, move || PIN_WAIT.set(Some(waits)));
        held_once(&c, "s", reply.unwrap());
    });
}
