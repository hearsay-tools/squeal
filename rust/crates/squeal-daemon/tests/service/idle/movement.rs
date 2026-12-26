//! Rotate a checked-out Claude wait after a successful Main comparison
//! rejects the draft. No second Prepare and no race against publication.
use super::*;
use crate::service::{hooks::drive::Step, private::grace::ELAPSED};
use std::rc::Rc;

fn armed(l: &Rc<Live>) -> (Session<'_>, WaitId) {
    let s = l.session("waiter", Harness::ClaudeCode);
    let Reply::Answer {
        report: Some(header),
        ..
    } = s
        .call(s.action(Event::Prompt { interactive: true }, 0))
        .unwrap()
    else {
        panic!("expected registration")
    };
    s.vote(header, true);
    l.blocked();
    let e = l.handle.hook_status(end()).unwrap();
    let key = e.files[0].key.clone();
    assert!(!key.is_empty());
    s.seed(Idle {
        revision: Some(e.revision as u64),
        owed: [(FILE.into(), Saved::Key(Some(key.into())))].into(),
        ..Idle::default()
    });
    let wait = s.park();
    l.release();
    (s, wait)
}

fn move_main(l: &Rc<Live>) {
    let other = l.clone();
    Step::before_idle_check(move || {
        // A peer's result of the failing test is in test_news's digest, but
        // it is not this consumer, its turn or the result it waits for.
        let peer = "INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,
             dirty,run_id,recorded_at,last_used_at)
             SELECT check_id,'peer','pass',1,'peer',1,0,'peer',1,1 FROM known_states
             WHERE worktree_id='@wt' AND outcome='fail'";
        super::withdrawn::write(&other, peer, false);
    });
}

fn rotated(l: &Rc<Live>) -> (Session<'_>, WaitId) {
    let (s, wait) = armed(l);
    move_main(l);
    let before = (s.idle(), s.contact(), s.mark());
    let next = pending(s.call(Action::Poll(wait.clone())).unwrap());
    assert_eq!(before, (s.idle(), s.contact(), s.mark()));
    assert!(matches!(s.call(Action::Poll(wait)), Err(Refusal::Conflict)));
    assert!(matches!(s.call(s.wait()), Err(Refusal::Busy)));
    (s, next)
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_main_before_offer_keeps_the_wait_and_wakes_once() {
    for prior in [false, true] {
        let l = Rc::new(Live::new());
        if prior {
            l.edit("import test from 'node:test';test('first error',()=>{});");
            l.settled();
        }
        let (s, next) = rotated(&l);
        let (report, text) = s.report(Action::Poll(next));
        assert!(text.contains("broken"), "{text}");
        if prior {
            assert!(text.contains("PASS -> FAIL"), "{text}");
        }
        s.vote(report, true);
        assert!(s.idle().is_none());
        let batch = Event::PostToolBatch { edited: false };
        let reply = s.call(s.action(batch, 0)).unwrap();
        assert!(
            matches!(
                reply,
                Reply::Answer {
                    report: None,
                    answer: Answer::Silent,
                    ..
                }
            ),
            "{:?}",
            reply.encode().unwrap()
        );
    }
}

/// The waiter does not come back from a refusal, and nothing else would wake
/// the session (032-904).
#[test]
#[ignore = "requires paired Node executables"]
fn a_run_that_begins_under_the_look_keeps_the_wake() {
    let l = Rc::new(Live::new());
    let (s, wait) = armed(&l);
    l.settled();
    let (looked, other) = (Rc::new(std::cell::Cell::new(false)), l.clone());
    let under = looked.clone();
    Step::before_idle_check(move || {
        let file = other.f.settings.root.join("late.test.mjs");
        fs::write(file, "import test from 'node:test';test('late',()=>{});").unwrap();
        super::wait(|| {
            let status = other.handle.hook_status(end());
            status.is_ok_and(|e| e.files.len() == 2)
        });
        under.set(true);
    });
    let (report, text) = s.report(Action::Poll(wait));
    assert!(looked.get() && text.contains("broken"), "{text}");
    s.vote(report, true);
    assert!(s.idle().is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn movement_spends_the_original_news_window_not_the_touch_grace() {
    let l = Rc::new(Live::new());
    let (s, wait) = armed(&l);
    let idle = s.idle();
    move_main(&l);
    ELAPSED.set(Some(59_970));
    let Reply::Pending { wait, retry_ms } = s.call(Action::Poll(wait)).unwrap() else {
        panic!("expected pending")
    };
    assert_eq!(retry_ms, 30);
    ELAPSED.set(Some(60_000));
    assert!(matches!(
        s.call(Action::Poll(wait)),
        Ok(Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        })
    ));
    ELAPSED.take();
    assert_eq!(s.idle(), idle);
}

#[test]
#[ignore = "requires paired Node executables"]
fn rotated_wait_still_requires_the_original_key() {
    let l = Rc::new(Live::new());
    let (s, wait) = rotated(&l);
    let key = s.idle().unwrap().owed[&FILE.into()].clone();
    l.edit(RED);
    wait_for_rekey(&l, key);
    let next = pending(s.call(Action::Poll(wait)).unwrap());
    assert!(s.idle().unwrap().owed.is_empty());
    s.call(Action::Cancel(next.clone())).unwrap();
    assert!(matches!(s.call(Action::Poll(next)), Err(Refusal::Conflict)));
}

fn wait_for_rekey(l: &Live, key: Saved) {
    wait(|| {
        l.handle.hook_status(end()).is_ok_and(|e| {
            e.files.first().is_some_and(|f| {
                f.phase == Some(squeal_scheduler::Phase::Settled)
                    && Saved::Key(Some(f.key.clone().into())) != key
            })
        })
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn neither_prompt_nor_replacement_can_resume_the_rotated_wait() {
    for replace in [false, true] {
        let l = Rc::new(Live::new());
        let (s, wait) = rotated(&l);
        if replace {
            let new = resume(&l.f.service, &l.f.settings, Harness::ClaudeCode, "waiter");
            assert!(new != s.who.action);
        } else {
            let idle = s.idle().unwrap();
            s.apply(Write::Prompt);
            s.seed(idle);
        }
        assert!(matches!(s.call(Action::Poll(wait)), Err(Refusal::Conflict)));
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_lost_offer_is_not_another_observation() {
    let l = Rc::new(Live::new());
    let (s, wait) = rotated(&l);
    let before = (s.idle(), s.contact(), s.mark());
    let lost = s.wake(Action::Poll(wait.clone()));
    assert!(matches!(s.call(Action::Poll(wait)), Err(Refusal::Conflict)));
    assert_eq!(before, (s.idle(), s.contact(), s.mark()));
    s.apply(Write::Prompt);
    assert!(matches!(
        s.call(Action::Verdict {
            report: lost,
            accepted: true
        }),
        Err(Refusal::Conflict)
    ));
}

#[test]
#[ignore = "requires paired Node executables"]
fn failed_policy_check_is_not_confirmed_movement() {
    let l = Rc::new(Live::new());
    let (s, wait) = armed(&l);
    let before = (s.idle(), s.contact(), s.mark());
    let path = l.f.settings.root.join("squeal.config.json");
    Step::before_idle_check(move || fs::write(path, "{}").unwrap());
    assert!(matches!(
        s.call(Action::Poll(wait)),
        Err(Refusal::Unavailable)
    ));
    assert_eq!(before, (s.idle(), s.contact(), s.mark()));
}
