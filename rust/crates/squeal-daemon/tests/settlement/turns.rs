use super::*;
use squeal_daemon::{receipts::WaitKind, settlement::idle};
use squeal_hooks::stop::{Idle, Saved};
use std::sync::Barrier;

fn handoff() -> Idle {
    Idle {
        owed: [
            ("a\0x".into(), Saved::Key(None)),
            ("a\0y".into(), Saved::Key(Some("K".into()))),
        ]
        .into(),
        revision: Some(0),
        handoff_ms: Some(3),
        new_test_files: true,
    }
}
fn end_turn() -> Action {
    Action::End {
        idle: handoff(),
        at_revision: Some(0),
    }
}

#[test]
fn prompt_invalidates_a_wake_and_a_slow_poll_even_when_idle_returns_with_identical_bytes() {
    let r = Rig::new();
    let (a, c) = r.register("A");
    let apply = |p: &Pin, action| {
        r.book
            .immediate(p, &c, action, end(), |_| Ok(true))
            .unwrap()
    };
    let first = apply(&a, end_turn());
    let wait = r.book.wait(&first, WaitKind::Slow, end(), ()).unwrap();
    let poll = r.book.poll(&first, &wait).unwrap();
    let before = r.read(|tx| c.turn(tx));
    let lease = r.book.reserve(&first, end()).unwrap();
    let id = r
        .book
        .offer(lease, r.read(|tx| Bundle::new(&c).wake(tx)))
        .unwrap();
    let prompt = apply(&first, Action::Prompt);
    let prompt2 = apply(&prompt, Action::Prompt);
    let second = apply(&prompt2, end_turn());
    assert_eq!(second.turn(), first.turn() + 2);
    assert!(r.read(|tx| c.turn(tx)) == before);
    assert!(r.book.defer(poll).is_err());
    for p in [&first, &second] {
        assert!(matches!(
            r.book.verdict(p, &id, true, 5, end()),
            Err(Error::Stale)
        ));
    }
    let hold = || Action::TakeHold {
        holds: 0,
        handoff_ms: 3,
        revision: 0,
    };
    assert!(matches!(
        r.book.immediate(&first, &c, hold(), end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
    let lease = r.book.reserve(&second, end()).unwrap();
    let id = r
        .book
        .offer(lease, r.read(|tx| Bundle::new(&c).wake(tx)))
        .unwrap();
    let woke = r
        .book
        .verdict(&second, &id, true, 6, end())
        .unwrap()
        .unwrap()
        .pin;
    assert_eq!(woke.turn(), second.turn() + 1);
    assert!(r.read(|tx| c.turn(tx)).idle.is_none());
    for p in [&second, &woke] {
        assert!(matches!(
            r.book.immediate(p, &c, hold(), end(), |_| Ok(true)),
            Err(Error::Stale)
        ));
    }
}

#[test]
fn immediate_holds_survive_lost_output_trim_and_resume_not_prompt() {
    let r = Rig::new();
    let (a, c) = r.register("A");
    let op = |p: &Pin, action| r.book.immediate(p, &c, action, end(), |_| Ok(true));
    let p = op(&a, Action::Prompt).unwrap();
    let count = || Action::CountHold { holds: 0 };
    op(&p, count()).unwrap();
    assert!(matches!(op(&p, count()), Err(Error::Stale)));
    assert!(matches!(
        op(
            &p,
            Action::End {
                idle: handoff(),
                at_revision: Some(2)
            }
        ),
        Err(Error::Moved)
    ));
    assert!(r.read(|tx| c.turn(tx)).idle.is_none());
    op(&p, end_turn()).unwrap();
    let mut next = handoff();
    next.owed.remove(&"a\0x".into());
    let trim = || Action::Trim {
        prior: handoff(),
        next: next.clone(),
    };
    op(&p, trim()).unwrap();
    assert!(matches!(op(&p, trim()), Err(Error::Stale)));
    let state = r.read(|tx| c.turn(tx));
    assert_eq!(state.holds, 1);
    assert_eq!(idle(&state.idle.unwrap()).unwrap(), next);
    assert_eq!(r.times("A"), (1, None));
    op(&p, Action::Seen(10)).unwrap();
    assert_eq!(r.times("A"), (10, None));
    let resumed = op(&p, Action::Resume).unwrap();
    assert_ne!(p.turn(), resumed.turn());
    op(&resumed, Action::Leaving(Some(20))).unwrap();
    let same = op(&resumed, Action::Resume).unwrap();
    assert_eq!(same.turn(), resumed.turn());
    r.read(|tx| {
        assert!(c.read(tx, Slot::Leaving)?.stored().is_none());
        assert_eq!(c.turn(tx)?.holds, 1);
        Ok(())
    });
    op(&same, Action::Prompt).unwrap();
    assert_eq!(r.read(|tx| c.turn(tx)).holds, 0);
}

#[test]
fn guarded_denial_is_immediate_once_even_if_both_commands_lose_output() {
    let r = Rig::new();
    let (p, c) = r.register("A");
    let deny = || Action::Deny {
        revision: 0,
        resume: false,
    };
    assert!(matches!(
        r.book.immediate(&p, &c, deny(), end(), |_| Ok(false)),
        Err(Error::Stale)
    ));
    assert!(matches!(
        r.book.immediate(
            &p,
            &c,
            Action::Deny {
                revision: 1,
                resume: true
            },
            end(),
            |_| Ok(true)
        ),
        Err(Error::Stale)
    ));
    let cut = Barrier::new(2);
    let race = || {
        cut.wait();
        r.book.immediate(&p, &c, deny(), end(), |_| Ok(true))
    };
    thread::scope(|s| {
        let t = s.spawn(race);
        assert_ne!(race().is_ok(), t.join().unwrap().is_ok());
    });
    assert!(matches!(
        r.book.immediate(&p, &c, deny(), end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
    r.read(|tx| {
        assert_eq!(
            c.read(tx, Slot::TestCommandDenied)?
                .stored()
                .unwrap()
                .as_i64(),
            Some(0)
        );
        assert!(c.turn(tx)?.idle.is_some());
        Ok(())
    });
}

#[test]
fn a_reserved_command_resumes_and_a_fast_hold_does_not_invalidate_active_stop_news() {
    let r = Rig::new();
    let (a, c) = r.register("A");
    let lease = r.book.reserve(&a, end()).unwrap();
    let p = r
        .book
        .immediate_reserved(
            lease,
            &c,
            Action::Deny {
                revision: 0,
                resume: true,
            },
            end(),
            |_| Ok(true),
        )
        .unwrap();
    assert_ne!(p.turn(), a.turn());
    let lease = r.book.reserve(&p, end()).unwrap();
    let effects = r.read(|tx| Bundle::new(&c).heard_at_stop(tx, true));
    let id = r.book.offer(lease, effects).unwrap();
    r.book
        .immediate(&p, &c, Action::CountHold { holds: 0 }, end(), |_| Ok(true))
        .unwrap();
    let result = r.book.verdict(&p, &id, true, 15, end()).unwrap().unwrap();
    assert_eq!(p.turn(), result.pin.turn());
    assert_eq!(r.times("A"), (15, Some(15)));
    assert_eq!(r.read(|tx| c.turn(tx)).holds, 1);
}

#[path = "handoff.rs"]
mod identity;
