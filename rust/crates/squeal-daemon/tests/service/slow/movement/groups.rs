//! The flight ends after Slow wins and checks the handoff but before the
//! registration owner receives Groups. Keep the original poll alive.
use super::*;
use crate::registration::{AFTER_GROUPS_SENT, BEFORE_GROUPS, GroupPin, Handle};
use std::io::ErrorKind::{TimedOut, WouldBlock};

fn mixed() -> Rc<Case> {
    mixed_with(10000, GATE)
}

pub(super) fn mixed_with(wait_ms: u32, x: &str) -> Rc<Case> {
    let f = fixture(wait_ms, x);
    let path = f.settings.root.join("squeal.config.json");
    let config = fs::read_to_string(&path).unwrap().replace(
        r#"{"name":"suite","runner":"nodeTest","at":"stop"}"#,
        r#"{"name":"suite","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"stop"},
           {"name":"other","runner":"nodeTest","tests":["**/y.test.mjs"],"at":"stop"}"#,
    );
    fs::write(path, config).unwrap();
    let other = GATE
        .replace("'x'", "'y'")
        .replace("throw Error('wrong');", "");
    fs::write(f.settings.root.join("y.test.mjs"), other).unwrap();
    let c = Rc::new(Case::new(f, Harness::Codex));
    c.event(|ctx| {
        let proof = ctx.engine().unwrap().evidence(end()).unwrap();
        assert_eq!(proof.files.len(), 2);
        assert!(
            proof
                .files
                .iter()
                .all(|f| f.required && !f.current && f.phase.is_none())
        );
        assert_eq!(proof.files[1].owner.as_deref(), Some("other"));
    });
    c
}

fn during_dispatch(c: &Rc<Case>, cut: impl FnOnce(&Case, &Handle) + 'static) -> WaitId {
    let token = pending(c.start());
    c.handoff(hooks::now().unwrap());
    c.event(|ctx| {
        let h = ctx.engine().unwrap().clone();
        assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
        wait(|| h.temp().join("starts").exists());
        let case = c.clone();
        BEFORE_GROUPS.set(Some(Box::new(move || {
            assert!(h.last().unwrap().executing);
            let release = case.f.stall();
            fs::write(h.temp().join("go"), "").unwrap();
            wait(|| {
                h.last()
                    .is_ok_and(|o| o.pending && o.running && !o.executing)
            });
            AFTER_GROUPS_SENT.set(Some(Box::new(move || {
                // FIFO: Groups has reached control and the writer is still stalled.
                assert!(!h.hook_status(end()).unwrap().ready);
                assert_eq!(h.fresh(end()).unwrap_err().kind(), WouldBlock);
                assert_eq!(
                    h.request_groups(&["suite"], end()).unwrap_err().kind(),
                    WouldBlock
                );
                cut(&case, &h);
                release.send(()).unwrap();
            })));
        })));
    });
    token
}

#[test]
#[ignore = "requires paired Node executables"]
fn completion_before_groups_dispatch_keeps_the_request() {
    let c = Rc::new(live(Harness::Codex, 10000, GATE));
    let token = during_dispatch(&c, |_, _| {});
    let next = pending(c.send(Action::Poll(token)).unwrap());
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        let last = h.last().unwrap();
        assert!(last.ready && !last.running && !last.pending && last.notifications == 1);
        assert_eq!(fs::read(h.temp().join("starts")).unwrap(), b"x");
    });
    let report = held(c.send(Action::Poll(next)).unwrap());
    assert_eq!(Step::slow_calls(), (1, 1));
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
    c.vote(report, true);
    silent(another_stop(&c));
}

#[test]
#[ignore = "requires paired Node executables"]
fn settlement_still_queues_the_other_group() {
    let c = mixed();
    let token = during_dispatch(&c, |_, _| {});
    let next = pending(c.send(Action::Poll(token)).unwrap());
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        wait(|| {
            h.hook_status(end())
                .unwrap()
                .files
                .iter()
                .all(|f| f.known.is_some())
        });
        assert_eq!(fs::read(h.temp().join("starts")).unwrap(), b"xy");
    });
    let report = held(c.send(Action::Poll(next)).unwrap());
    assert_eq!(Step::slow_calls(), (1, 1));
    assert_eq!(c.state().0.holds, 1);
    c.vote(report, true);
}

fn other_not_queued(h: &Handle) {
    let proof = h.hook_status(end()).unwrap();
    let other = proof.files.iter().find(|f| f.path == "y.test.mjs").unwrap();
    assert!(other.phase.is_none() && other.known.is_none());
    assert!(!fs::read(h.temp().join("starts")).unwrap().contains(&b'y'));
}

#[test]
#[ignore = "requires paired Node executables"]
fn identical_end_during_publication_invalidates_the_dispatch() {
    let c = mixed();
    let token = during_dispatch(&c, |case, _| {
        case.event(|ctx| {
            let pin = ctx.pins.as_ref().unwrap().0.clone();
            // Commit a second End ahead of settlement, with identical idle
            // bytes. Neither generation, timestamp nor turn can distinguish it.
            let replace = Job::new("replace", Priority::Edit, move |tx| {
                let before = pin.handoff_stamp(tx)?.unwrap();
                let patch = pin.end_turn(tx, pin.turn(tx)?)?;
                assert!(crate::consumers::apply(tx, &[patch])?);
                let after = pin.handoff_stamp(tx)?.unwrap();
                assert!(before != after && before.at() == after.at());
                Ok(())
            });
            drop(case.f.service.writers[0].submit(replace).unwrap());
        });
    });
    let epoch = c.state().2;
    assert!(matches!(c.send(Action::Poll(token)), Err(Refusal::Busy)));
    assert_eq!(Step::slow_calls(), (1, 1));
    let (turn, recorded, after) = c.state();
    assert!(recorded && turn.idle.is_some() && turn.holds == 0 && epoch == after);
    c.event(|ctx| other_not_queued(ctx.engine().unwrap()));
}

#[test]
#[ignore = "requires paired Node executables"]
fn withdrawal_during_publication_rejects_all_names() {
    let c = mixed();
    c.handoff(hooks::now().unwrap());
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        let pin = group_pin(ctx);
        let release = stall(&c, h);
        let path = c.f.settings.root.join("x.test.mjs");
        AFTER_GROUPS_SENT.set(Some(Box::new(move || {
            fs::write(path, RED).unwrap();
            release.send(()).unwrap();
        })));
        let result = h.dispatch_groups(&["suite", "other"], end(), Some(pin));
        assert_eq!(result.unwrap_err().kind(), WouldBlock);
        wait(|| h.last().is_ok_and(|o| o.ready && !o.running));
        other_not_queued(h);
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_asks_for_its_groups_again_after_a_withdrawal() {
    let c = mixed();
    let token = during_dispatch(&c, |case, _| {
        fs::write(case.f.settings.root.join("x.test.mjs"), RED).unwrap();
    });
    let next = pending(c.send(Action::Poll(token)).unwrap());
    assert_eq!(Step::slow_calls(), (1, 1));
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        wait(|| {
            let proof = h.fresh(end());
            proof.is_ok_and(|proof| proof.files.iter().all(|f| f.current))
        });
        // The edited file writes no start of its own.
        assert_eq!(fs::read(h.temp().join("starts")).unwrap(), b"xy");
    });
    let report = held(c.send(Action::Poll(next)).unwrap());
    assert_eq!(c.state().0.holds, 1);
    c.vote(report, true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn expiry_while_stalled_does_not_queue_later() {
    let c = mixed();
    c.handoff(hooks::now().unwrap());
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        let pin = group_pin(ctx);
        let release = stall(&c, h);
        let other = h.clone();
        AFTER_GROUPS_SENT.set(Some(Box::new(move || {
            assert!(!other.hook_status(end()).unwrap().ready);
            assert_eq!(other.refresh(false, end()).unwrap_err().kind(), WouldBlock);
        })));
        let deadline = Instant::now() + Duration::from_millis(500);
        let result = h.dispatch_groups(&["suite", "other"], deadline, Some(pin));
        assert_eq!(result.unwrap_err().kind(), TimedOut);
        assert!(Instant::now() >= deadline && h.last().unwrap().pending);
        release.send(()).unwrap();
        wait(|| {
            h.last()
                .is_ok_and(|o| o.ready && !o.running && o.notifications == 1)
        });
        other_not_queued(h);
    });
}

fn group_pin(ctx: &hooks::Live<'_>) -> GroupPin {
    let h = ctx.engine().unwrap();
    let consumer = ctx.pins.as_ref().unwrap().0.clone();
    GroupPin {
        handoff: writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            consumer.handoff_stamp(tx)
        })
        .unwrap()
        .unwrap(),
        consumer,
        policy: h.hook_status(end()).unwrap().loaded().clone(),
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn groups_at_discovery_inventory_ack_and_pending_results_all_see_the_settled_file() {
    use std::sync::Mutex;
    // Stop at the last publication before the next control call. Queue that
    // call before releasing the owner, even for the one-step ready window.
    // The run loads a module by a name that no walk can tell: only then its end
    // needs a new listing (032-602).
    let beyond = GATE.replace(" throw", " await import(['.','late.mjs'].join('/'));throw");
    assert_ne!(beyond, GATE);
    for (ready, results) in [(false, false), (true, false), (false, true)] {
        let mut f = fixture(10000, &beyond);
        fs::write(f.settings.root.join("late.mjs"), "").unwrap();
        let (entered, rx) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let once = Mutex::new(Some(gate));
        f.service.owners.on_publication(move |j| {
            let c = j.engine().control();
            if c.running
                && !c.executing
                && c.ready == ready
                && c.pending == results
                && j.engine().pending_run().is_some() == results
            {
                let Some(gate) = once.lock().unwrap().take() else {
                    return;
                };
                entered.send(()).unwrap();
                gate.recv_timeout(Duration::from_secs(8)).unwrap();
            }
        });
        let c = Case::new(f, Harness::Codex);
        c.handoff(hooks::now().unwrap());
        c.event(|ctx| {
            let h = ctx.engine().unwrap();
            h.evidence(end()).unwrap();
            let pin = group_pin(ctx);
            assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
            wait(|| h.temp().join("starts").exists());
            fs::write(h.temp().join("go"), "").unwrap();
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
            AFTER_GROUPS_SENT.set(Some(Box::new(move || release.send(()).unwrap())));
            assert_eq!(h.dispatch_groups(&["suite"], end(), Some(pin)).unwrap(), 0);
            let last = h.last().unwrap();
            assert!(last.ready && !last.running && !last.pending && last.notifications == 1);
            assert_eq!(fs::read(h.temp().join("starts")).unwrap(), b"x");
        });
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn unchanged_group_names_do_not_authorize_a_changed_policy() {
    let c = mixed();
    c.handoff(hooks::now().unwrap());
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        let pin = group_pin(ctx);
        let path = c.f.settings.root.join("squeal.config.json");
        let updated = fs::read_to_string(&path).unwrap().replace("10000", "9000");
        fs::write(path, updated).unwrap();
        assert_ne!(h.evidence(end()).unwrap().loaded(), &pin.policy);
        let release = stall(&c, h);
        AFTER_GROUPS_SENT.set(Some(Box::new(move || release.send(()).unwrap())));
        let result = h.dispatch_groups(&["suite", "other"], end(), Some(pin));
        assert_eq!(result.unwrap_err().kind(), WouldBlock);
        other_not_queued(h);
    });
}
