use super::*;
use crate::socket::native::Prior;

fn admit(case: &Case, stamp: Stamp) -> Result<Reply> {
    let op = Operation::Admit {
        engine: Some(case.id.clone()),
        prior: Prior::Expected(stamp),
    };
    native_hook(&case.f, &batch(), op).map(|(_, reply)| reply)
}

#[test]
fn stamped_admit_retains_owed_registration_then_pays_it_once() {
    for applies in [true, false] {
        let case = active();
        let (e, old) = owner(&case);
        let prior = preflight(&case, end()).unwrap();
        lose(&case, applies).send(()).unwrap();
        let mut stale = prior.clone();
        stale.turn += 1;
        assert!(matches!(admit(&case, stale), Err(Refusal::Conflict)));
        let mut wrong = prior.clone();
        wrong.generation.0 = "g00000000000000000000000000000000".into();
        assert!(matches!(admit(&case, wrong), Err(Refusal::Conflict)));
        assert_eq!(e.book.quiescent(&old), Err(receipts::Error::Busy));
        let Reply::Answer {
            report: Some(id),
            answer: Answer::Context(text),
            ..
        } = admit(&case, prior).unwrap()
        else {
            panic!("lost registration")
        };
        assert!(!text.is_empty());
        case.vote(id.clone(), true).unwrap();
        assert_eq!(case.vote(id, true), Err(Refusal::Conflict));
        preflight(&case, end()).unwrap();
        case.step(batch().action, |ctx, _| {
            let c = &ctx.pins.as_ref().unwrap().0;
            writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                assert!(c.read(tx, Slot::RegistrationOwed)?.stored().is_none());
                Ok(())
            })
            .unwrap();
            Ok(Miss)
        })
        .unwrap();
    }
}

#[test]
fn rotation_and_nonordinary_silence_stay_quarantined() {
    let idle = Case::new();
    lose(&idle, true).send(()).unwrap();
    wait(|| idle.revision() == Some(71));
    assert!(matches!(preflight(&idle, end()), Err(Refusal::Busy)));
    let case = active();
    let release = case.f.stall();
    let result = case.step(batch().action, |ctx, _| {
        let mut b = bundle(ctx, 71);
        b.contact = settlement::Contact::Seen;
        ctx.deadline = Instant::now() + Duration::from_millis(100);
        reserve(ctx)?.silent(ctx, b, |_| Ok(true), silent(ctx))
    });
    release.send(()).unwrap();
    assert!(matches!(result, Err(Refusal::Unavailable)));
    wait(|| case.revision() == Some(71));
    assert!(matches!(preflight(&case, end()), Err(Refusal::Busy)));
}

#[test]
fn never_steal_a_live_submitter() {
    let case = active();
    let (e, p) = owner(&case);
    let release = case.f.stall();
    thread::scope(|scope| {
        let writing = scope.spawn(|| {
            case.step(batch().action, |ctx, _| {
                let mut b = bundle(ctx, 73);
                b.contact = settlement::Contact::Seen;
                reserve(ctx)?
                    .ordinary()
                    .silent(ctx, b, |_| Ok(true), silent(ctx))
            })
        });
        wait(|| e.book.quiescent(&p) == Err(receipts::Error::Busy));
        assert!(matches!(preflight(&case, end()), Err(Refusal::Busy)));
        release.send(()).unwrap();
        writing.join().unwrap().unwrap();
    });
    e.book.quiescent(&p).unwrap();
    assert_eq!(case.revision(), Some(73));
}

#[test]
fn a_late_epoch_change_on_the_same_generation_fences_the_original_admit() {
    let case = active();
    let (e, old) = owner(&case);
    let prior = preflight(&case, end()).unwrap();
    let mut consumer = None;
    case.step(batch().action, |ctx, _| {
        consumer = Some(ctx.pins.as_ref().unwrap().0.clone());
        Ok(Miss)
    })
    .unwrap();
    let c = consumer.unwrap();
    let [main, code, _] = &case.f.service.writers;
    let (release, stalled) = mpsc::sync_channel(1);
    drop(
        code.submit(Job::new("stall", Priority::Edit, move |_| {
            stalled.recv_timeout(Duration::from_secs(8)).unwrap();
            Ok(())
        }))
        .unwrap(),
    );
    wait(|| code.stats().active);
    lose(&case, true).send(()).unwrap();
    thread::scope(|scope| {
        let entry = scope.spawn(|| admit(&case, prior.clone()));
        wait(|| code.stats().depth > 0 && e.book.current(&old) == Err(receipts::Error::Stale));
        let moved = main
            .submit(Job::new("epoch", Priority::Edit, move |tx| {
                c.advance_turn(tx)
            }))
            .unwrap();
        assert!(matches!(
            moved.wait_until(end()),
            writer::Completion::Committed(())
        ));
        release.send(()).unwrap();
        assert!(matches!(entry.join().unwrap(), Err(Refusal::Conflict)));
    });
    assert!(matches!(admit(&case, prior), Err(Refusal::Conflict)));
    assert!(matches!(preflight(&case, end()), Err(Refusal::Conflict)));
    assert!(matches!(
        e.book.enroll(old.identity().clone()),
        Err(receipts::Error::Busy)
    ));
}

#[test]
fn a_same_generation_rebind_defeats_even_a_drained_finisher() {
    let case = active();
    let s = &case.f.service;
    let (e, old) = owner(&case);
    let route = receipts::Route {
        server: s.server.clone(),
        root: case.f.settings.root.to_str().unwrap().into(),
        registration: case.id.clone(),
    };
    let who = old.identity().clone();
    let (key, _) = restored(s, &e, who.action.clone());
    let saved = writer::snapshot(&s.scratch, StoreKind::Main, |tx| {
        let c = key.resolve(tx)?.unwrap();
        Ok(receipts::Saved {
            registered_at: c.registered_at(),
            epoch: c.turn_stamp(tx)?.stamp(None).turn,
            holds: c.turn(tx)?.holds,
        })
    })
    .unwrap();
    lose(&case, true).send(()).unwrap();
    let claim = || {
        s.lifecycle
            .exclusive(end(), || {
                let receipts::Ordinary::Lost(candidate) =
                    e.book.ordinary(&route, who.clone()).unwrap()
                else {
                    panic!("expected ambiguity")
                };
                Ok(candidate.isolate(saved, end()).unwrap())
            })
            .unwrap()
    };
    let drained = claim().drain(end()).unwrap();
    // Even three successful barriers are insufficient after the deadline.
    s.lifecycle
        .exclusive(end(), || {
            assert!(matches!(
                drained.restore(saved, Instant::now()),
                Err(receipts::Error::Expired)
            ));
            assert!(matches!(
                e.book.resolve(&route, &who),
                Err(receipts::Error::Busy)
            ));
            Ok(())
        })
        .unwrap();
    let drained = claim().drain(end()).unwrap();
    // Exercise the expiry-lost-to-contact ordering at the receipt seam.
    s.lifecycle
        .exclusive(end(), || {
            assert_eq!(
                e.book.revoke_matching("s", Some("main"), Some(&old)),
                Err(receipts::Error::Stale)
            );
            assert!(e.book.revoke_matching("s", Some("main"), None).unwrap());
            e.book.drain().unwrap();
            let fresh = e.book.enroll(who).unwrap();
            let held = e.book.reserve(&fresh, end()).unwrap();
            assert!(matches!(
                drained.restore(saved, end()),
                Err(receipts::Error::Stale)
            ));
            e.book.release(held).unwrap();
            Ok(())
        })
        .unwrap();
}

#[test]
fn stop_preflight_and_paired_prompt_do_not_initiate_recovery() {
    let case = active();
    let (e, p) = owner(&case);
    lose(&case, false).send(()).unwrap();
    let mut stop = batch();
    let Action::Prepare(prepare_stop) = &mut stop.action else {
        unreachable!()
    };
    prepare_stop.event = Event::Stop {
        active: false,
        guarded: false,
    };
    let op = Operation::EnginePreflight(case.id.clone());
    assert!(matches!(
        case.f.service.native(&case.f.settings, &op, &stop, end()),
        Err(Refusal::Busy)
    ));
    case.step(
        prepare("main", Some(p.identity().action.clone())).action,
        |ctx, _| {
            assert!(matches!(reserve(ctx), Err(Refusal::Busy)));
            Ok(Miss)
        },
    )
    .unwrap();
    assert_eq!(e.book.quiescent(&p), Err(receipts::Error::Busy));
    preflight(&case, end()).unwrap();
}
