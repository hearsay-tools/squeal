//! 032-461: a sole attended waiter starts alongside the silent Stop write.
use super::*;
use crate::{
    socket::native::{Operation, Prior, Route},
    waiter_lock,
};
use settlement::Action as Write;

fn admit(s: &Session<'_>) -> Result<Reply, Refusal> {
    admit_action(s, s.wait())
}

fn admit_action(s: &Session<'_>, action: Action) -> Result<Reply, Refusal> {
    let stamp = s.read(|tx, c| Ok(c.turn_stamp(tx)?.stamp(None)));
    let op = Operation::Admit {
        engine: Some(s.registration.clone()),
        prior: Prior::Expected(stamp),
    };
    let (route, reply) = native_hook(s.f, &s.hook(action), op)?;
    assert!(route == Route::Engine(s.registration.clone()));
    Ok(reply)
}

fn engine(s: &Session<'_>) -> Arc<hooks::Engine> {
    s.f.service
        .registry
        .lock()
        .unwrap()
        .active(&s.f.settings.root, &s.registration, end())
        .unwrap()
}

fn during<T>(s: &Session<'_>, action: Write, run: impl FnOnce(&receipts::Pin) -> T) -> T {
    let f = s.f;
    let engine = engine(s);
    let (_, pin) = restored(&f.service, &engine, s.who.action.clone());
    let c = s.read(|_, c| Ok(c.clone()));
    let release = f.stall();
    thread::scope(|scope| {
        let write = scope.spawn(|| engine.book.immediate(&pin, &c, action, end(), |_| Ok(true)));
        wait(|| {
            engine.book.quiescent(&pin) == Err(receipts::Error::Busy)
                && f.service.writers[0].stats().depth > 0
        });
        let reply = run(&pin);
        release.send(()).unwrap();
        write.join().unwrap().unwrap();
        reply
    })
}

fn silent() -> Write {
    Write::End {
        idle: Idle::default(),
        at_revision: None,
    }
}

#[test]
fn first_admit_during_same_turn_end() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let key = s.read(|_, c| Ok(c.key().clone()));
    let scratch = &f.service.scratch;
    let _lock = waiter_lock::acquire(scratch, &key).unwrap().unwrap();
    assert!(waiter_lock::acquire(scratch, &key).unwrap().is_none());
    for action in [silent(), Write::RecordWait] {
        let wait = during(&s, action, |pin| {
            let first = pending(admit(&s).expect("first engine Admit refused"));
            let other = s.action(Event::Wait { timeout_ms: 60_000 }, 12_000);
            assert!(matches!(admit_action(&s, other), Err(Refusal::Busy)));
            let next = pending(s.call(Action::Poll(first.clone())).unwrap());
            assert!(matches!(
                s.call(Action::Poll(first)),
                Err(Refusal::Conflict)
            ));
            let e = engine(&s);
            assert!(matches!(
                e.book.poll(pin, &next),
                Err(receipts::Error::Busy)
            ));
            assert!(matches!(
                e.book.reserve(pin, end()),
                Err(receipts::Error::Busy)
            ));
            next
        });
        assert!(s.idle().is_some());
        let next = pending(s.call(Action::Poll(wait)).unwrap());
        s.call(Action::Cancel(next)).unwrap();
    }
}

#[test]
fn cancellation_prompt_and_consumer_replacement_retire_the_original_wait() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let cancelled = during(&s, silent(), |_| {
        let id = pending(admit(&s).unwrap());
        s.call(Action::Cancel(id.clone())).unwrap();
        id
    });
    assert!(matches!(
        s.call(Action::Poll(cancelled)),
        Err(Refusal::Conflict)
    ));
    let stale = during(&s, Write::Prompt, |_| pending(admit(&s).unwrap()));
    assert!(matches!(
        s.call(Action::Poll(stale)),
        Err(Refusal::Conflict)
    ));
    let stale = during(&s, silent(), |_| pending(admit(&s).unwrap()));
    assert!(open(&f.service, &f.settings) != s.who.action);
    assert!(matches!(
        s.call(Action::Poll(stale)),
        Err(Refusal::Conflict)
    ));
}

#[test]
fn first_checkout_rechecks_durable_epoch_and_policy_on_the_same_receipt() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let first = during(&s, silent(), |_| pending(admit(&s).unwrap()));
    let c = s.read(|_, c| Ok(c.clone()));
    let (_, pin) = restored(&f.service, &engine(&s), s.who.action.clone());
    // Move only the durable epoch, leaving the receipt counter unchanged.
    let mut ticket = f.service.writers[0]
        .submit(Job::new("epoch", Priority::Edit, move |tx| {
            c.advance_turn(tx)
        }))
        .unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(writer::Completion::Committed(())) => true,
        _ => panic!("epoch write failed"),
    });
    engine(&s).book.current(&pin).unwrap();
    assert!(matches!(
        s.call(Action::Poll(first)),
        Err(Refusal::Conflict)
    ));
    let second = during(&s, silent(), |_| pending(admit(&s).unwrap()));
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"waitMs":10}}"#,
    )
    .unwrap();
    assert!(matches!(
        s.call(Action::Poll(second)),
        Err(Refusal::Conflict)
    ));
}

#[test]
fn busy_never_restores_time_or_authority_after_ambiguous_end() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let engine = engine(&s);
    let (_, pin) = restored(&f.service, &engine, s.who.action.clone());
    let c = s.read(|_, c| Ok(c.clone()));
    let release = f.stall();
    let by = Instant::now() + Duration::from_millis(150);
    assert!(matches!(
        engine.book.immediate(&pin, &c, silent(), by, |_| Ok(true)),
        Err(settlement::Error::Ambiguous)
    ));
    release.send(()).unwrap();
    engine.book.drain().unwrap();
    let late = s.action(Event::Wait { timeout_ms: 10_000 }, 12_001);
    assert!(matches!(admit_action(&s, late), Err(Refusal::Unavailable)));
    let short = s.action(Event::Wait { timeout_ms: 10_000 }, 11_600);
    let first = pending(admit_action(&s, short).unwrap());
    let next = pending(s.call(Action::Poll(first)).unwrap());
    assert!(matches!(
        engine.book.poll(&pin, &next),
        Err(receipts::Error::Busy)
    ));
    thread::sleep(Duration::from_millis(401));
    assert!(matches!(
        s.call(Action::Poll(next)),
        Err(Refusal::Unavailable)
    ));
    assert!(matches!(
        engine.book.reserve(&pin, end()),
        Err(receipts::Error::Busy)
    ));
}

#[test]
fn rejected_encoding_releases_the_unexposed_rotated_wait() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let stamp = s.read(|tx, c| Ok(c.turn_stamp(tx)?.stamp(None)));
    let result = f.service.admit_idle(
        &f.settings,
        &s.registration,
        &s.hook(s.wait()),
        &Prior::Expected(stamp),
        end(),
        |_, reply| {
            pending(reply);
            Err(Refusal::TooLarge)
        },
    );
    assert!(matches!(result, Err(Refusal::TooLarge)));
    let next = pending(admit(&s).unwrap());
    s.call(Action::Cancel(next)).unwrap();
}

#[path = "admission/attended.rs"]
mod attended;

#[test]
fn busy_delays_observe_the_same_news_cutoff_and_touch_grace() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let clock = crate::service::faults::peer_clock::EventClock::start();
    let last = during(&s, silent(), |_| {
        let short = s.action(Event::Wait { timeout_ms: 10_000 }, 9_800);
        let Reply::Pending { wait, retry_ms } = admit_action(&s, short).unwrap() else {
            panic!("expected wait")
        };
        assert_eq!(retry_ms, 200);
        clock.advance(125);
        let Reply::Pending { wait, retry_ms } = s.call(Action::Poll(wait)).unwrap() else {
            panic!("expected rotation")
        };
        assert_eq!(retry_ms, 75);
        clock.advance(75);
        // The extra two seconds can only touch Seen. No busy spin here.
        pending(s.call(Action::Poll(wait)).unwrap())
    });
    assert!(matches!(
        s.call(Action::Poll(last)),
        Ok(Reply::Answer {
            answer: Answer::Silent,
            report: None,
            ..
        })
    ));
}

#[test]
fn confirmed_wait_checked_out_just_before_end_can_defer_but_not_beat_cancel() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    for cancel in [false, true] {
        let first = pending(admit(&s).unwrap());
        let result = f.service.event(
            &f.settings.root,
            &s.registration,
            &s.hook(Action::Poll(first.clone())),
            end(),
            |ctx, hook| {
                let step = hooks::drive::Step::take(ctx, hook)?;
                // No owed scope. End starts after checkout, before re-parking.
                assert!(s.idle().is_none_or(|idle| idle.owed.is_empty()));
                during(&s, silent(), |_| {
                    assert!(matches!(
                        s.call(Action::Poll(first.clone())),
                        Err(Refusal::Conflict)
                    ));
                    if cancel {
                        s.call(Action::Cancel(first))?;
                    }
                    step.defer(ctx, 250)
                })
            },
        );
        if cancel {
            assert!(matches!(result, Err(Refusal::Conflict)));
        } else {
            let id = pending(Reply::decode(&result.unwrap()).unwrap());
            let next = pending(s.call(Action::Poll(id)).unwrap());
            s.call(Action::Cancel(next)).unwrap();
        }
    }
}

/// 032-398: a waiter whose Poll reply was lost admits its original request
/// again. It replaces only its own parked token: neither a checkout of it nor
/// another waiter process of this session, told apart by its entry clock or
/// window. Processes equal in both cannot meet here: the flock admits one.
#[test]
fn a_returning_waiter_replaces_only_its_own_parked_token() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let own = s.wait();
    let Action::Prepare(p) = &own else { panic!() };
    let mut later = p.clone();
    later.started_ms += 1;
    let mut wider = p.clone();
    wider.event = Event::Wait { timeout_ms: 60_001 };
    let others = [later, wider].map(Action::Prepare);
    let lost = pending(admit_action(&s, own.clone()).unwrap());
    for other in &others {
        assert!(matches!(
            admit_action(&s, other.clone()),
            Err(Refusal::Busy)
        ));
    }
    let next = pending(admit_action(&s, own.clone()).unwrap());
    assert!(matches!(s.call(Action::Poll(lost)), Err(Refusal::Conflict)));
    let e = engine(&s);
    let (_, pin) = restored(&f.service, &e, s.who.action.clone());
    let poll = e.book.poll(&pin, &next).unwrap();
    assert!(matches!(admit_action(&s, own.clone()), Err(Refusal::Busy)));
    let parked = e.book.defer(poll).unwrap();
    let last = pending(admit_action(&s, own).unwrap());
    assert!(matches!(
        s.call(Action::Poll(parked)),
        Err(Refusal::Conflict)
    ));
    let last = pending(s.call(Action::Poll(last)).unwrap());
    s.call(Action::Cancel(last)).unwrap();
}

#[path = "admission/line.rs"]
mod line;
#[path = "admission/pressure.rs"]
mod pressure;
