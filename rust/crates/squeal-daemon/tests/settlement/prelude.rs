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

#[test]
fn equal_ms_child_marks_and_active_resume_cannot_retarget_admission() {
    let r = Rig::new();
    let (p, c) = r.register_agent("one", "child");
    let p = r
        .book
        .immediate(&p, &c, Action::Resume, end(), |_| Ok(true))
        .unwrap();
    let h = hook(
        &c,
        Event::SubagentStop {
            active: true,
            fork: false,
        },
    );
    let turn = r.read(|tx| c.turn_stamp(tx));
    let mark = || {
        r.book
            .mark_leaving_stamped(&p, &turn, 17, end(), |_| Ok(true))
            .unwrap()
            .1
    };
    let compare =
        |tx: &Transaction<'_>, prior: &Prior| compare_prior(tx, c.key(), Some(&c), &h, prior);
    let stamp = mark();
    let mut altered = stamp.clone();
    altered.leave.as_mut().unwrap().at += 1;
    assert!(r.read(|tx| Ok(compare(tx, &Prior::Expected(altered)).is_err())));
    let first = Prior::Expected(stamp);
    let original = r.read(|tx| compare(tx, &first)).unwrap();
    assert_eq!(original.at(), 17);
    let second = Prior::Expected(mark());
    let current = r.read(|tx| {
        assert!(turn.current(tx)?);
        assert!(compare(tx, &first).is_err());
        let current = compare(tx, &second)?.unwrap();
        assert!(current.current(tx, &c)?);
        assert_eq!(current.at(), original.at());
        Ok(current)
    });
    assert!(matches!(
        r.book
            .mark_leaving_stamped(&p, &turn, 20, end(), |_| Ok(false)),
        Err(Error::Stale)
    ));
    assert!(r.read(|tx| current.current(tx, &c)));
    let next = r
        .book
        .immediate(&p, &c, Action::Resume, end(), |_| Ok(true))
        .unwrap();
    assert_eq!(p.turn(), next.turn());
    r.read(|tx| {
        assert!(turn.current(tx)?);
        assert!(c.leave_stamp(tx)?.is_none());
        assert!(compare(tx, &second).is_err());
        Ok(())
    });
    let next = r
        .book
        .immediate(&next, &c, Action::Prompt, end(), |_| Ok(true))
        .unwrap();
    assert!(matches!(
        r.book
            .mark_leaving_stamped(&next, &turn, 17, end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
    assert!(r.read(|tx| c.leave_stamp(tx)).is_none());
}

#[test]
fn missing_is_an_observation_not_proof_of_uninterrupted_absence() {
    let r = Rig::new();
    let key = Key::new(&r.root, "one", "main").unwrap();
    let (_, peer) = r.register("peer");
    let mut h = hook(&peer, Event::PostToolUse);
    h.session = "one".into();
    let check = |tx: &Transaction<'_>| compare_prior(tx, &key, None, &h, &Prior::Missing);
    assert!(r.read(|tx| preflight(tx, &key, None, h.harness)).is_none());
    assert!(r.read(check).is_none());
    let (p, c) = r.register("one");
    r.read(|tx| {
        assert!(check(tx).is_err());
        assert!(compare_prior(tx, &key, Some(&c), &h, &Prior::Missing).is_err());
        assert!(preflight(tx, &key, Some(&peer), h.harness).is_err());
        Ok(())
    });
    r.book.revoke(&p).unwrap();
    r.book.drain().unwrap();
    assert!(r.write(move |tx| c.end(tx, 1)));
    // The intervening registration has departed. There is no absence epoch.
    assert!(r.read(check).is_none());
}

#[test]
fn paired_needs_the_explicit_generation_and_same_ms_replacement_rejects_both_priors() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let mut h = hook(&c, Event::Prompt { interactive: true });
    let key = c.key();
    let expected = Prior::Expected(
        r.read(|tx| preflight(tx, key, Some(&c), h.harness))
            .unwrap(),
    );
    r.read(|tx| {
        assert!(compare_prior(tx, key, Some(&c), &h, &expected)?.is_none());
        assert!(compare_prior(tx, key, Some(&c), &h, &Prior::Paired).is_err());
        let mut other = h.clone();
        other.harness = Harness::Codex;
        assert!(compare_prior(tx, key, Some(&c), &other, &expected).is_err());
        other = h.clone();
        other.session = "peer".into();
        assert!(compare_prior(tx, key, Some(&c), &other, &expected).is_err());
        Ok(())
    });
    let Request::Prepare(prepare) = &mut h.action else {
        unreachable!()
    };
    prepare.generation = Some(c.generation().clone());
    assert!(
        r.read(|tx| compare_prior(tx, key, Some(&c), &h, &Prior::Paired))
            .is_none()
    );
    r.book.revoke(&p).unwrap();
    r.book.drain().unwrap();
    let (_, next) = r.register("one");
    assert_eq!(next.registered_at(), c.registered_at());
    let unpinned = hook(&next, Event::Prompt { interactive: true });
    r.read(|tx| {
        assert!(preflight(tx, key, Some(&c), h.harness).is_err());
        assert!(compare_prior(tx, key, Some(&next), &h, &Prior::Paired).is_err());
        assert!(compare_prior(tx, key, Some(&next), &unpinned, &expected).is_err());
        Ok(())
    });
}

#[test]
fn full_width_epoch_is_not_the_receipt_turn_and_corruption_never_defaults() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let h = hook(&c, Event::PostToolUse);
    let replace = |prefix: &str, value: String| {
        let key = format!("{prefix}:{}", r.root);
        assert_eq!(
            r.write(move |tx| tx.execute("UPDATE meta SET value=? WHERE key=?", [&value, &key])),
            1
        );
    };
    replace(
        "dev.consumer-turn",
        format!(r#"{{"one\nmain":"{}:{}"}}"#, c.generation().0, u64::MAX),
    );
    let capture = |tx: &Transaction<'_>| preflight(tx, c.key(), Some(&c), h.harness);
    let turn = r.read(|tx| c.turn_stamp(tx));
    let mut stamp = r.read(capture).unwrap();
    assert_eq!(stamp.turn, u64::MAX);
    assert_eq!(p.turn(), 0);
    let (_, confirmed) = r
        .book
        .record_wait_stamped(&p, &turn, end(), |_| Ok(true))
        .unwrap();
    assert!(stamp == confirmed);
    stamp.turn -= 1;
    let compare =
        |tx: &Transaction<'_>, prior: &Prior| compare_prior(tx, c.key(), Some(&c), &h, prior);
    let prior = Prior::Expected(confirmed);
    r.read(|tx| {
        assert!(compare(tx, &prior)?.is_none());
        assert!(compare(tx, &Prior::Expected(stamp)).is_err());
        Ok(())
    });
    replace("dev.consumer-turn", "{}".into());
    assert!(r.read(|tx| Ok(capture(tx).is_err())));
    assert!(matches!(
        r.book.record_wait_stamped(&p, &turn, end(), |_| Ok(true)),
        Err(Error::RolledBack)
    ));
    replace("dev.consumer-generation", "[".into());
    r.read(|tx| {
        assert!(preflight(tx, c.key(), None, h.harness).is_err());
        assert!(compare(tx, &prior).is_err());
        Ok(())
    });
}

#[test]
fn a_foreign_receipt_harness_cannot_write_a_wait_record() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    r.book.revoke(&p).unwrap();
    r.book.drain().unwrap();
    let wrong = r
        .book
        .enroll(Hook {
            harness: Harness::Codex,
            session: "one".into(),
            agent: "main".into(),
            action: c.generation().clone(),
        })
        .unwrap();
    assert!(matches!(
        r.book
            .record_wait_stamped(&wrong, &turn, end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
    assert!(r.read(|tx| c.read(tx, Slot::StopWait)).stored().is_none());
}

#[test]
fn a_wire_nonce_cannot_replace_the_missing_half_of_a_leave() {
    let r = Rig::new();
    let (p, c) = r.register_agent("one", "child");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let (_, stamp) = r
        .book
        .mark_leaving_stamped(&p, &turn, 17, end(), |_| Ok(true))
        .unwrap();
    let h = hook(
        &c,
        Event::SubagentStop {
            active: false,
            fork: false,
        },
    );
    let key = format!("dev.consumer-leave:{}", r.root);
    assert_eq!(
        r.write(move |tx| tx.execute("DELETE FROM meta WHERE key=?", [&key])),
        1
    );
    r.read(|tx| {
        assert!(compare_prior(tx, c.key(), Some(&c), &h, &Prior::Expected(stamp)).is_err());
        Ok(())
    });
}
