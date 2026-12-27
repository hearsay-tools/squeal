//! Release a real JS flight after projection and before validation, with
//! the old wait still checked out. No second Prepare to recover a poll.
use super::*;
use crate::service::hooks::drive::Step;
use std::rc::Rc;

fn completing(wait_ms: u32, cut: impl FnOnce(&Case, WaitId) + 'static) -> (Rc<Case>, WaitId) {
    let c = Rc::new(live(Harness::Codex, wait_ms, GATE));
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    c.event(|ctx| {
        assert_eq!(
            ctx.engine()
                .unwrap()
                .request_groups(&["suite"], end())
                .unwrap(),
            1
        );
        let handle = ctx.engine().unwrap().clone();
        let case = c.clone();
        let checked_out = token.clone();
        wait(|| handle.temp().join("starts").exists());
        Step::before_slow_check(move |s| {
            assert!(!s.facts.as_ref().unwrap().fresh);
            fs::write(handle.temp().join("go"), "").unwrap();
            wait(|| {
                handle
                    .last()
                    .is_ok_and(|o| !o.running && !o.pending && o.notifications == 1)
            });
            assert_eq!(s.recheck().unwrap_err().to_string(), "inspection changed");
            cut(&case, checked_out);
        });
    });
    (c, token)
}

fn rotated(c: &Case, token: WaitId) -> WaitId {
    let reply = c.send(Action::Poll(token.clone())).unwrap();
    assert!(matches!(reply, Reply::Pending { retry_ms: 1, .. }));
    assert!(matches!(
        c.send(Action::Poll(token)),
        Err(Refusal::Conflict)
    ));
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_some());
    assert_eq!(turn.holds, 0);
    pending(reply)
}

fn completed(wait_ms: u32, accept: bool) {
    let (c, token) = completing(wait_ms, |_, _| {});
    let next = rotated(&c, token);
    let report = held(c.send(Action::Poll(next)).unwrap());
    assert_eq!(Step::slow_calls(), (1, 0));
    assert_eq!(c.state().0.holds, 1);
    c.vote(report, accept);
    silent(c.start());
    assert_eq!(c.state().0.holds, 1);
    if !accept {
        // Takeover survived the loss. Only the exact news is still owed.
        c.vote(held(another_stop(&c)), true);
    }
    silent(another_stop(&c));
    silent(another_stop(&c));
    c.event(|ctx| {
        assert_eq!(
            fs::read(ctx.engine().unwrap().temp().join("starts")).unwrap(),
            b"x"
        )
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn completion_during_timeout_discards_the_open_hold_not_the_wait() {
    completed(0, true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn completion_before_request_then_rejected_news() {
    completed(10000, false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn cancellation_during_completion_prevents_rotation() {
    let (c, token) = completing(10000, |c, id| {
        assert!(matches!(c.send(Action::Cancel(id.clone())), Ok(Reply::Cancelled(t)) if t == id));
    });
    assert!(matches!(
        c.send(Action::Poll(token)),
        Err(Refusal::Conflict)
    ));
    assert_eq!(c.state().0.holds, 0);
    c.vote(held(another_stop(&c)), true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn prompt_during_completion_rejects_even_the_same_stamp() {
    let (c, token) = completing(0, |c, _| {
        let stamp = c.state().0.idle.unwrap().handoff_at.unwrap();
        c.write(Write::Prompt);
        c.handoff(stamp);
    });
    let epoch = c.state().2;
    assert!(matches!(
        c.send(Action::Poll(token)),
        Err(Refusal::Conflict)
    ));
    let (turn, _, next) = c.state();
    assert!(epoch < next && turn.idle.is_some());
    assert_eq!(turn.holds, 0);
    c.vote(held(another_stop(&c)), true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_handoff_before_dispatch_does_not_spend_name_or_accept_stamp() {
    let c = Rc::new(live(Harness::Codex, 10000, GATE));
    let token = pending(c.start());
    let stamp = hooks::now().unwrap();
    c.handoff(stamp - 1);
    let case = c.clone();
    Step::before_slow_check(move |s| {
        with_owed_file(&case, stamp);
        assert_eq!(
            s.recheck().unwrap_err().to_string(),
            "main evidence changed"
        );
    });
    let next = rotated(&c, token);
    assert_eq!(Step::slow_calls(), (1, 0));
    c.event(|ctx| {
        let observed = ctx.engine().unwrap().hook_status(end()).unwrap();
        assert!(!matches!(
            observed.files[0].phase,
            Some(squeal_scheduler::Phase::Queued | squeal_scheduler::Phase::Running(_))
        ));
    });
    // Both the earlier stamp and its tentative asked set must be gone.
    let asked = pending(c.send(Action::Poll(next)).unwrap());
    c.event(|ctx| wait(|| ctx.engine().unwrap().temp().join("starts").exists()));
    // Move just the idle file list as a Pending poll validates. Neither a
    // fresh request nor a reset of the already accepted handoff is allowed.
    move_idle(&c, stamp);
    let next = rotated(&c, asked);
    let reply = c.send(Action::Poll(next)).unwrap();
    assert!(matches!(reply, Reply::Pending { retry_ms: 250, .. }));
    c.event(|ctx| fs::write(ctx.engine().unwrap().temp().join("go"), "").unwrap());
    c.vote(held(finished(&c, pending(reply))), true);
    assert_eq!(Step::slow_calls(), (1, 1));
    c.event(|ctx| {
        assert_eq!(
            fs::read(ctx.engine().unwrap().temp().join("starts")).unwrap(),
            b"x"
        )
    });
}

fn idle(stamp: i64) -> Idle {
    Idle {
        handoff_ms: Some(stamp as u64),
        owed: [(
            "app\0x.test.mjs".into(),
            squeal_hooks::stop::Saved::Key(None),
        )]
        .into(),
        ..Idle::default()
    }
}

pub(super) fn with_owed_file(c: &Case, stamp: i64) {
    c.write(Write::End {
        idle: idle(stamp),
        at_revision: None,
    });
}

pub(super) fn move_idle(c: &Rc<Case>, stamp: i64) {
    let case = c.clone();
    Step::before_slow_check(move |s| {
        // Every End replaces the handoff, even with identical bytes. Trim
        // changes only the file list and leaves the original nonce in place.
        case.write(Write::Trim {
            prior: idle(stamp),
            next: Idle {
                owed: Default::default(),
                ..idle(stamp)
            },
        });
        assert_eq!(
            s.recheck().unwrap_err().to_string(),
            "main evidence changed"
        );
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn invalid_policy_is_not_observation_movement() {
    let c = live(Harness::Codex, 10000, RED);
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    let policy = c.f.settings.root.join("squeal.config.json");
    Step::before_slow_check(move |_| fs::write(policy, "{").unwrap());
    assert!(matches!(
        c.send(Action::Poll(token)),
        Err(Refusal::Unavailable)
    ));
    assert_eq!(c.state().0.holds, 0);
}

// 032-171: the flight is settling when Slow inspects. Finish publication
// before Fresh even starts, not between reply and projection.
#[test]
#[ignore = "requires paired Node executables"]
fn pending_result_published_before_fresh_keeps_the_same_poll() {
    publish(false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn pending_result_published_after_fresh_dispatch_keeps_the_same_poll() {
    publish(true);
}

fn publish(after_dispatch: bool) {
    let c = live(Harness::Codex, 10000, GATE);
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    c.event(|ctx| {
        let h = ctx.engine().unwrap().clone();
        let release = stall(&c, &h);
        assert!(!ctx.presence().unwrap().scanned);
        if after_dispatch {
            crate::registration::AFTER_FRESH_SENT.set(Some(Box::new(move || {
                // FIFO: the owner has taken Fresh and polled once, still stalled.
                let inspection = h.hook_status(end()).unwrap();
                assert!(!inspection.ready && !inspection.fresh);
                release.send(()).unwrap();
            })));
            return;
        }
        crate::hook_read::BEFORE_FRESH.set(Some(Box::new(move || {
            let last = h.last().unwrap();
            assert!(last.pending && !last.ready);
            release.send(()).unwrap();
            wait(|| {
                h.last()
                    .is_ok_and(|o| o.ready && !o.running && o.notifications == 1)
            });
        })));
    });
    let report = held(c.send(Action::Poll(token)).unwrap());
    assert_eq!(Step::slow_calls(), (1, 0));
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
    c.vote(report, true);
    silent(another_stop(&c));
    silent(another_stop(&c));
}

fn stall(c: &Case, h: &crate::registration::Handle) -> std::sync::mpsc::SyncSender<()> {
    assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
    wait(|| h.temp().join("starts").exists());
    let release = c.f.stall();
    fs::write(h.temp().join("go"), "").unwrap();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.pending && o.running && !o.executing)
    });
    release
}

#[test]
#[ignore = "requires paired Node executables"]
fn settling_fresh_is_exclusive_but_inspectable_until_original_deadline() {
    use std::io::ErrorKind::{TimedOut, WouldBlock};
    let c = live(Harness::Codex, 10000, GATE);
    c.event(|ctx| {
        let h = ctx.engine().unwrap().clone();
        let release = stall(&c, &h);
        let other = h.clone();
        crate::registration::AFTER_FRESH_SENT.set(Some(Box::new(move || {
            assert!(!other.hook_status(end()).unwrap().ready);
            assert_eq!(other.fresh(end()).unwrap_err().kind(), WouldBlock);
            assert_eq!(other.refresh(false, end()).unwrap_err().kind(), WouldBlock);
            assert_eq!(other.published(end()).unwrap_err().kind(), WouldBlock);
        })));
        let deadline = Instant::now() + Duration::from_millis(500);
        assert_eq!(h.fresh(deadline).unwrap_err().kind(), TimedOut);
        assert!(Instant::now() >= deadline);
        assert!(h.last().unwrap().pending);
        // Mailbox round trip after expiry, even with Main still blocked.
        assert!(!h.hook_status(end()).unwrap().ready);
        release.send(()).unwrap();
        assert!(h.fresh(end()).unwrap().files[0].current);
        assert_eq!(fs::read(h.temp().join("starts")).unwrap(), b"x");
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn settling_fresh_refuses_withdrawal_during_discovery() {
    let c = live(Harness::Codex, 10000, GATE);
    c.event(|ctx| {
        let h = ctx.engine().unwrap().clone();
        let release = stall(&c, &h);
        let other = h.clone();
        let path = c.f.settings.root.join("x.test.mjs");
        crate::registration::AFTER_FRESH_SENT.set(Some(Box::new(move || {
            assert!(!other.hook_status(end()).unwrap().ready);
            fs::write(path, RED).unwrap();
            release.send(()).unwrap();
        })));
        assert_eq!(
            h.fresh(end()).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    });
}

#[path = "movement/groups.rs"]
mod groups;

#[path = "movement/starts.rs"]
mod starts;

#[path = "movement/edits.rs"]
mod edits;
