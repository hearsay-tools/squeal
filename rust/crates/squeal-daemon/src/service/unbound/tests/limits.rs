use super::*;
use std::sync::{
    Weak,
    atomic::{AtomicUsize, Ordering},
};

#[test]
fn no_eviction_or_oversubscription_including_a_cancelled_checkout() {
    let table = Table::default();
    let reserve = || table.reserve(&settings(), &prepare(), expiry());
    let mut queued = (0..32).map(|_| reserve().unwrap()).collect::<Vec<_>>();
    assert!(matches!(reserve(), Err(Refusal::Busy)));
    let id = queued.pop().unwrap().park(ProgressFixture).unwrap();
    let poll = control(Action::Poll(id.clone()));
    let (checked, _) = table.poll(&settings(), &poll).unwrap();
    assert!(matches!(reserve(), Err(Refusal::Busy)));
    table
        .cancel(&settings(), &control(Action::Cancel(id)))
        .unwrap();
    assert!(matches!(reserve(), Err(Refusal::Busy)));
    assert_eq!(checked.spend(), Err(Refusal::Conflict));
    let id = reserve().unwrap().park(ProgressFixture).unwrap();
    let poll = control(Action::Poll(id));
    assert!(matches!(reserve(), Err(Refusal::Busy)));
    drop(table.poll(&settings(), &poll).unwrap());
    assert!(table.poll(&settings(), &poll).is_err());
    let mut last = reserve().unwrap();
    last.win().unwrap();
    assert!(matches!(reserve(), Err(Refusal::Busy)));
    drop(last);
    for slot in queued {
        slot.spend().unwrap();
    }
    assert!(table.slots.lock().unwrap().is_empty());
}

#[test]
fn bounds_apply_before_retention_and_overflow_never_rotates() {
    struct Bytes(usize);
    impl Progress for Bytes {
        fn retained(&self) -> Result<Retained<'_>> {
            Ok(Retained {
                slow: None,
                other_bytes: self.0,
            })
        }
    }
    let table = Table::default();
    let mut excessive = settings();
    excessive
        .env
        .insert("X".into(), "a".repeat(256 * 1024).into());
    assert!(matches!(
        table.reserve(&excessive, &prepare(), expiry()),
        Err(Refusal::TooLarge)
    ));
    // Individually legal settings cannot crowd the original Prepare out.
    excessive
        .env
        .insert("X".into(), "a".repeat(256 * 1024 - 32).into());
    assert!(excessive.check_size().is_ok());
    assert!(matches!(
        table.reserve(&excessive, &prepare(), expiry()),
        Err(Refusal::TooLarge)
    ));
    let mut large = prepare();
    large.session = "a".repeat(1025).into();
    assert!(matches!(
        table.reserve(&settings(), &large, expiry()),
        Err(Refusal::TooLarge)
    ));
    assert!(matches!(
        table.reserve(&settings(), &prepare(), Instant::now()),
        Err(Refusal::Conflict)
    ));
    assert!(matches!(
        table.reserve(
            &settings(),
            &prepare(),
            Instant::now() + Duration::from_secs(3601)
        ),
        Err(Refusal::Invalid)
    ));
    for bytes in [256 * 1024 + 1, usize::MAX] {
        let id = table
            .reserve(&settings(), &prepare(), expiry())
            .unwrap()
            .park(Bytes(256 * 1024))
            .unwrap();
        let poll = control(Action::Poll(id));
        assert!(table.reserve(&settings(), &poll, expiry()).is_err());
        let (checked, _) = table.poll(&settings(), &poll).unwrap();
        assert!(matches!(checked.park(Bytes(bytes)), Err(Refusal::TooLarge)));
        assert!(table.poll(&settings(), &poll).is_err());
    }
    assert!(table.slots.lock().unwrap().is_empty());
}

#[test]
fn real_slow_machine_counts_spent_names_and_cached_bytes_together() {
    struct Machine(stop::Slow, usize);
    impl Progress for Machine {
        fn retained(&self) -> Result<Retained<'_>> {
            Ok(Retained {
                slow: Some(&self.0),
                other_bytes: self.1,
            })
        }
    }
    let table = Table::default();
    for (count, extra, ok) in [(1024, 0, true), (1024, 1, false), (1025, 0, false)] {
        let names = (0..count)
            .map(|i| format!("{i:0width$}", width = if count > 1024 { 4 } else { 256 }))
            .collect::<Vec<_>>();
        let names = names.iter().map(String::as_str).collect::<Vec<_>>();
        let required = stop::Required {
            tests: &names,
            open_tests: &names,
            ..Default::default()
        };
        let mut machine = stop::Slow::begin(Harness::ClaudeCode, 0, 0, 500., &required).unwrap();
        let view = stop::View {
            idle: true,
            handoff_ms: Some(0),
            ..Default::default()
        };
        assert!(matches!(
            machine.poll(1, &view, &required),
            stop::SlowAction::Pending(_)
        ));
        let result = table
            .reserve(&settings(), &prepare(), expiry())
            .unwrap()
            .park(Machine(machine, extra));
        if ok {
            let (slot, Machine(mut slow, _)) = table
                .poll(&settings(), &control(Action::Poll(result.unwrap())))
                .unwrap();
            slot.spend().unwrap();
            assert!(matches!(
                slow.poll(
                    2,
                    &stop::View {
                        endpoint: true,
                        ..view
                    },
                    &required
                ),
                stop::SlowAction::Pending(_)
            ));
        } else {
            assert!(matches!(result, Err(Refusal::TooLarge)));
        }
    }
}

#[test]
fn lost_pending_reply_expires_and_cleanup_runs_outside_the_lock() {
    struct Resource(Weak<Table<Self>>, Arc<AtomicUsize>);
    impl Progress for Resource {
        fn retained(&self) -> Result<Retained<'_>> {
            ProgressFixture.retained()
        }
    }
    impl Drop for Resource {
        fn drop(&mut self) {
            if let Some(table) = self.0.upgrade() {
                assert!(table.slots.try_lock().is_ok());
            }
            self.1.fetch_add(1, Ordering::Relaxed);
        }
    }
    let table = Arc::new(Table::default());
    let drops = Arc::new(AtomicUsize::new(0));
    let end = Instant::now() + Duration::from_millis(500);
    let park = || {
        table
            .reserve(&settings(), &prepare(), end)
            .unwrap()
            .park(Resource(Arc::downgrade(&table), drops.clone()))
            .unwrap()
    };
    table
        .cancel(&settings(), &control(Action::Cancel(park())))
        .unwrap();
    let lost = control(Action::Poll(park()));
    let (slot, resource) = table
        .poll(&settings(), &control(Action::Poll(park())))
        .unwrap();
    let (in_flight, _work) = table
        .poll(&settings(), &control(Action::Poll(park())))
        .unwrap();
    thread::sleep(end.saturating_duration_since(Instant::now()));
    table.reap();
    assert_eq!(drops.load(Ordering::Relaxed), 2);
    assert!(table.poll(&settings(), &lost).is_err());
    assert!(matches!(slot.park(resource), Err(Refusal::Conflict)));
    assert_eq!(in_flight.spend(), Err(Refusal::Conflict));
    assert!(table.slots.lock().unwrap().is_empty());
}
