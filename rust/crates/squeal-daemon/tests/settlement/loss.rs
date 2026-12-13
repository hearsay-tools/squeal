//! 032-128: cut the handoff after deciding, then inspect the committed prefix.
use super::*;
use squeal_daemon::{consumers::Entry, settlement::Tests};
use squeal_engine::outcomes::Outcome;
use squeal_hooks::stop::{Idle, Saved};

fn handoff() -> Action {
    Action::End {
        idle: Idle {
            owed: [("a\0x".into(), Saved::Key(None))].into(),
            revision: Some(0),
            handoff_ms: Some(3),
            new_test_files: true,
        },
        at_revision: Some(0),
    }
}

fn news(tx: &Transaction<'_>, c: &consumers::Pin, stop: bool) -> Result<Bundle> {
    let mut bundle = if stop {
        Bundle::new(c).heard_at_stop(tx, true)?
    } else {
        Bundle::new(c).heard(tx, true)?
    };
    bundle.tests = Some(Tests {
        view: c.view(tx)?,
        updates: vec![(
            1,
            Some(Entry {
                outcome: Outcome::Fail,
                fingerprint: Some("shown".into()),
                told_at: 4,
            }),
        )],
        advance: None,
    });
    Ok(bundle)
}

fn paid(r: &Rig) -> (Pin, consumers::Pin) {
    paid_agent(r, "main")
}

fn paid_agent(r: &Rig, agent: &str) -> (Pin, consumers::Pin) {
    let (p, c) = r.register_agent("a", agent);
    let pin = c.clone();
    r.write(move |tx| {
        tx.execute(
            "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
            VALUES(1,'test','a','x','one',0,1)",
            [],
        )?;
        assert!(consumers::apply(
            tx,
            &[pin.read(tx, Slot::RegistrationOwed)?.clear()]
        )?);
        Ok(())
    });
    (p, c)
}

fn assert_news(r: &Rig, c: &consumers::Pin, accepted: bool) {
    assert_eq!(
        r.times("a"),
        if accepted { (5, Some(5)) } else { (1, None) }
    );
    let told = r.read(|tx| Ok(c.view(tx)?.told(1)));
    assert_eq!(
        told.and_then(|t| t.fingerprint),
        accepted.then(|| "shown".into())
    );
}

#[test]
fn paid_prompt_resets_before_handoff_but_hearing_waits_for_acceptance() {
    let r = Rig::new();
    let (p, c) = paid(&r);
    let apply = |p: &Pin, a| r.book.immediate(p, &c, a, end(), |_| Ok(true)).unwrap();
    apply(&p, Action::CountHold { holds: 0 });
    apply(&p, handoff());
    apply(&p, Action::Leaving(Some(3)));
    let mut prior = r.read(|tx| c.turn(tx));
    prior.holds = 0;
    let mut pin = p;
    for accepted in [false, true] {
        let reset = apply(&pin, Action::ResetPrompt);
        assert_eq!(reset.turn(), pin.turn() + 1);
        assert!(r.read(|tx| c.turn(tx)) == prior);
        let lease = r.book.reserve(&reset, end()).unwrap();
        let id = r
            .book
            .offer(lease, r.read(|tx| news(tx, &c, false)))
            .unwrap();
        let result = r.book.verdict(&reset, &id, accepted, 5, end()).unwrap();
        assert_news(&r, &c, accepted);
        r.read(|tx| {
            assert_eq!(c.turn(tx)?.idle.is_none(), accepted);
            assert_eq!(c.read(tx, Slot::Leaving)?.stored().is_none(), accepted);
            Ok(())
        });
        if accepted {
            assert_eq!(result.unwrap().pin.turn(), reset.turn() + 1);
        } else {
            assert!(result.is_none());
        }
        pin = reset;
    }
}

#[test]
fn null_prompt_delta_retakes_idle_without_a_vote() {
    let r = Rig::new();
    let (p, c) = paid(&r);
    let reset = r
        .book
        .immediate(&p, &c, Action::ResetPrompt, end(), |_| Ok(true))
        .unwrap();
    let lease = r.book.reserve(&reset, end()).unwrap();
    let silent = r.read(|tx| Bundle::new(&c).heard(tx, false));
    let settled = r
        .book
        .silent(lease, silent, 5, end(), |_| Ok(true))
        .unwrap();
    assert_eq!(settled.pin.turn(), reset.turn() + 1);
    assert!(r.read(|tx| c.turn(tx)).idle.is_none());
    assert_eq!(r.times("a"), (5, None));
}

#[test]
fn fast_block_without_delta_is_immediate_even_if_reason_is_lost() {
    for agent in ["main", "child"] {
        let r = Rig::new();
        let (p, c) = paid_agent(&r, agent);
        if agent == "child" {
            r.book
                .immediate(&p, &c, Action::Leaving(Some(3)), end(), |_| Ok(true))
                .unwrap();
        }
        let lease = r.book.reserve(&p, end()).unwrap();
        let silent = r.read(|tx| Bundle::new(&c).heard_at_stop(tx, false));
        let settled = r
            .book
            .silent(lease, silent, 4, end(), |_| Ok(true))
            .unwrap();
        let effect = if agent == "child" {
            Action::Leaving(None)
        } else {
            Action::CountHold { holds: 0 }
        };
        r.book
            .immediate(&settled.pin, &c, effect, end(), |_| Ok(true))
            .unwrap();
        // No report to vote on. Losing the block text cannot undo these writes.
        assert_eq!(r.times("a"), (4, None));
        r.read(|tx| {
            assert_eq!(c.turn(tx)?.holds, i64::from(agent == "main"));
            assert!(c.turn(tx)?.idle.is_none());
            assert!(c.read(tx, Slot::Leaving)?.stored().is_none());
            Ok(())
        });
    }
}

#[test]
fn slow_block_counts_and_activates_before_news_and_never_charges_twice() {
    for accepted in [false, true] {
        let r = Rig::new();
        let (p, c) = paid(&r);
        for action in [Action::RecordWait, handoff()] {
            r.book
                .immediate(&p, &c, action, end(), |_| Ok(true))
                .unwrap();
        }
        let hold = Action::TakeHold {
            holds: 0,
            handoff_ms: 3,
            revision: 0,
        };
        let active = r.book.immediate(&p, &c, hold, end(), |_| Ok(true)).unwrap();
        assert_eq!(active.turn(), p.turn() + 1);
        let lease = r.book.reserve(&active, end()).unwrap();
        let id = r
            .book
            .offer(lease, r.read(|tx| news(tx, &c, true)))
            .unwrap();
        let prior = r.read(|tx| c.turn(tx));
        assert_eq!(prior.holds, 1);
        assert!(prior.idle.is_none());
        assert_news(&r, &c, false);
        r.book.verdict(&active, &id, accepted, 5, end()).unwrap();
        assert_news(&r, &c, accepted);
        assert!(r.read(|tx| c.turn(tx)) == prior);
        assert!(r.read(|tx| Ok(c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode))));
    }
}

#[path = "loss/fast.rs"]
mod fast;

#[path = "loss/leave.rs"]
mod leave;
