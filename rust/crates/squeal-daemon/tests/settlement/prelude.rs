//! 032-162: compare a distinct admission to the original, committed prelude.
use super::*;
use squeal_daemon::{
    consumers::{compare_prior, preflight},
    socket::native::Prior,
};
use squeal_hooks::{Action as Request, Event, Prepare};

fn hook(c: &consumers::Pin, event: Event) -> Hook {
    let id = c.key().identity();
    Hook {
        harness: Harness::ClaudeCode,
        session: id.session_id.as_str().into(),
        agent: id.agent_id.as_str().into(),
        action: Request::Prepare(Box::new(Prepare {
            generation: None,
            started_ms: 1,
            process: None,
            command: "squeal".into(),
            skill: None,
            event,
        })),
    }
}

#[test]
fn record_wait_does_not_follow_a_prompt_with_identical_public_state() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let h = hook(&c, Event::StopSlow { guarded: false });
    let turn = r.read(|tx| c.turn_stamp(tx));
    let initial = r
        .read(|tx| preflight(tx, c.key(), Some(&c), h.harness))
        .unwrap();
    let prior = Prior::Expected(initial);
    let check = |tx: &Transaction<'_>| compare_prior(tx, c.key(), Some(&c), &h, &prior);
    assert!(r.read(|tx| Ok(check(tx).is_err())));
    let (p, stamp) = r
        .book
        .record_wait_stamped(&p, &turn, end(), |_| Ok(true))
        .unwrap();
    assert!(Prior::Expected(stamp) == prior);
    assert!(r.read(check).is_none());
    let before = r.read(|tx| c.turn(tx));
    let next = r
        .book
        .immediate(&p, &c, Action::ResetPrompt, end(), |_| Ok(true))
        .unwrap();
    r.read(|tx| {
        assert!(c.turn(tx)? == before);
        assert!(c.read(tx, Slot::StopWait)?.waits(h.harness));
        assert!(check(tx).is_err());
        Ok(())
    });
    assert!(matches!(
        r.book
            .record_wait_stamped(&next, &turn, end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
}
