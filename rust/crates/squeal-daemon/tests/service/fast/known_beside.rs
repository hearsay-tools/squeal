//! 032-895: a session that Squeal knows stops while another one starts or
//! ends. That writes the rows that all sessions of a worktree share.
use super::policy::{block, delayed};
use super::*;
use crate::hook_read::BEFORE_HOLD;
use std::rc::Rc;

pub(super) fn lifecycle(c: &Case, session: &str, action: Lifecycle) {
    let hook = Hook {
        harness: c.who,
        session: session.into(),
        agent: "main".into(),
        action,
    };
    let root = c.f.settings.root.clone();
    let request = Request::HookLifecycle { root, hook };
    c.f.service.dispatch(request, end()).unwrap();
}

pub(super) fn starts(c: &Case, session: &str) {
    let origin = Origin::Start { source: None };
    let process = None;
    lifecycle(c, session, Lifecycle::Open { process, origin });
}

/// Runs `beside` after the Stop of "s" has decided, before it counts its hold.
fn stop_beside(c: &Case, beside: impl FnOnce() + 'static) -> Result<Reply, Refusal> {
    BEFORE_HOLD.set(Some(Box::new(beside)));
    let mut hook = delayed(false);
    hook.harness = c.who;
    let reply = call(&c.f, &c.id, hook);
    assert!(BEFORE_HOLD.take().is_none());
    reply
}

fn held_once(c: &Case, reply: Reply) {
    let (text, _) = block(reply);
    assert!(text.contains("sq run suite --wait"), "{text}");
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn another_session_that_starts_does_not_cost_a_known_one_its_answer() {
    let c = Rc::new(Case::new(Harness::Codex, REQUIRED, RED));
    c.open("main");
    let other = c.clone();
    let reply = stop_beside(&c, move || starts(&other, "other"));
    held_once(&c, reply.unwrap());
}

#[test]
#[ignore = "requires paired Node executables"]
fn another_session_that_ends_does_not_cost_a_known_one_its_answer() {
    let c = Rc::new(Case::new(Harness::Codex, REQUIRED, RED));
    c.open("main");
    starts(&c, "other");
    let other = c.clone();
    let reply = stop_beside(&c, move || {
        let generation = None;
        lifecycle(&other, "other", Lifecycle::EndSession { generation });
    });
    held_once(&c, reply.unwrap());
}

/// The rule that stays: the own session's end or new start wins.
#[test]
#[ignore = "requires paired Node executables"]
fn the_same_session_that_starts_or_ends_still_refuses() {
    for ends in [false, true] {
        let c = Rc::new(Case::new(Harness::Codex, REQUIRED, RED));
        c.open("main");
        let other = c.clone();
        let reply = stop_beside(&c, move || {
            if ends {
                let generation = None;
                lifecycle(&other, "s", Lifecycle::EndSession { generation });
            } else {
                starts(&other, "s");
            }
        });
        assert!(reply.is_err());
        assert_eq!(c.turn("main").map_or(0, |(turn, _)| turn.holds), 0);
    }
}
