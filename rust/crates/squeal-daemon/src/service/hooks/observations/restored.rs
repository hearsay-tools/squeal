use super::*;
use crate::socket::native::{Prior, Route};
use squeal_hooks::Reply;

#[test]
fn lost_finishes_release_capacity_even_without_challenge_cleanup() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let c = Case::new();
    let by = Instant::now() + Duration::from_millis(500);
    let reserve = |end| {
        c.service
            .reserve_observer(&c.settings, &c.hook, &c.clock, end)
    };
    let lost = (0..32).map(|_| reserve(by).unwrap()).collect::<Vec<_>>();
    assert!(matches!(reserve(end()), Err(Refusal::Busy)));
    let prior = c.peer_stamp();
    let before = c.service.writers[0].stats().submitted;
    assert!(matches!(
        c.service
            .peer_slow(&c.settings, &c.hook, &prior, end(), |_, _| panic!()),
        Err(Refusal::Busy)
    ));
    assert_eq!(before, c.service.writers[0].stats().submitted);
    std::thread::sleep(by.saturating_duration_since(Instant::now()));
    let fresh = (0..32).map(|_| reserve(end()).unwrap()).collect::<Vec<_>>();
    drop(lost);
    assert!(matches!(reserve(end()), Err(Refusal::Busy)));
    drop(fresh);
    assert!(reserve(end()).is_ok());
}

impl Case {
    fn peer_stamp(&self) -> Prior {
        let mut stamp = None;
        self.peer(end(), |ctx| {
            let pin = &ctx.pins.as_ref().unwrap().0;
            stamp = Some(
                writer::snapshot(ctx.scratch, StoreKind::Main, |tx| pin.turn_stamp(tx))
                    .unwrap()
                    .stamp(None),
            );
            Ok(())
        })
        .unwrap();
        Prior::Expected(stamp.unwrap())
    }
}

#[test]
fn authenticated_finish_after_peer_burn_can_bind_or_park_without_recording() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for first_engine in [false, true] {
        let mut c = Case::new();
        // 220's proof fixture uses a synthetic 20 s wait. Actual admission
        // must agree with the unchanged policy (default 120 s).
        let clock = read_clock(&c.clock).unwrap();
        let local = clock.resume(clock.origin_ns).unwrap();
        let machine = Slow::begin(
            c.hook.harness,
            clock.started_ms,
            0,
            120_000.0,
            &Required {
                tests: &["suite"],
                ..Default::default()
            },
        )
        .unwrap();
        c.bytes = c.original.freeze(machine, None, None, local).unwrap();
        let slot = c
            .service
            .reserve_observer(&c.settings, &c.hook, &c.clock, end())
            .unwrap();
        let by = slot.deadline();
        let n = c.open(by).unwrap();
        let engine = first_engine.then(|| c.register());
        let result = c
            .transfers
            .finish(SERVER, n, Some((c.b, &c.bytes)))
            .unwrap();
        let before = c.service.writers[0].stats().submitted;
        let value = c
            .service
            .restore_observer(slot, result, end(), |route, reply| {
                assert!(route == engine.clone().map(Route::Engine));
                Ok(reply.encode().unwrap())
            })
            .unwrap();
        let Reply::Pending { wait, .. } = Reply::decode(&value).unwrap() else {
            panic!("lost handoff wait")
        };
        assert!(c.finish(n).is_err());
        // The challenge cutoff applies only to Finish. A subsequent peer
        // poll still has the original event budget, not the proof window.
        let checkout = engine.is_none().then(|| {
            let poll = Hook {
                action: Action::Poll(wait.clone()),
                ..c.hook.clone()
            };
            let (slot, _) = c.service.observations.poll(&c.settings, &poll).unwrap();
            assert!(slot.expiry() > by);
            slot
        });
        let cancel = Hook {
            action: Action::Cancel(wait),
            ..c.hook.clone()
        };
        let observed = c
            .service
            .observe(&c.settings, &cancel, end(), |route, reply| {
                assert!(route.is_none() && matches!(reply, Reply::Cancelled(_)));
                Ok(reply.encode().unwrap())
            });
        if let Some(id) = engine {
            assert!(matches!(observed, Err(Refusal::Conflict)));
            c.service
                .event(
                    &c.settings.root,
                    &id,
                    &cancel,
                    end(),
                    crate::service::hooks::drive,
                )
                .unwrap();
        } else {
            observed.unwrap();
            assert!(checkout.unwrap().spend().is_err());
            assert_eq!(c.service.writers[0].stats().submitted, before);
        }
        assert_eq!(crate::service::hooks::drive::Step::slow_calls(), (0, 0));
    }
}

#[test]
fn proof_alone_cannot_restore_a_different_group_budget() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let c = Case::new();
    let reservation = c
        .service
        .reserve_observer(&c.settings, &c.hook, &c.clock, end())
        .unwrap();
    let nonce = c.open(reservation.deadline()).unwrap();
    let finished = c
        .transfers
        .finish(SERVER, nonce, Some((c.b, &c.bytes)))
        .unwrap();
    // Valid proof but 20 s in the frozen machine, 120 s in the root policy.
    assert!(
        c.service
            .restore_observer(reservation, finished, end(), |_, _| panic!())
            .is_err()
    );
    assert!(c.finish(nonce).is_err());
}
