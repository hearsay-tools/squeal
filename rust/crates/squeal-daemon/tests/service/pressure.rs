//! 032-1104: the owner has offered its rest. A call or an answer in
//! progress still owns the place, even after the use grace.
use super::*;
use crate::{receipts::WaitKind, service::faults::Fixture};
use squeal_hooks::{Generation, Harness, Hook};

fn offered(f: &Fixture) -> (Registry, Arc<Engine>) {
    let handle = Handle::offered(&f.settings);
    let engine = Arc::new(Engine::new(&f.service, f.settings.clone(), handle, 0));
    let mut r = Registry::default();
    r.roots.insert(
        f.settings.root.clone().into_os_string(),
        Slot::Active {
            engine: engine.clone(),
            activity: Activity {
                used: Instant::now() - Duration::from_secs(2),
                ..Activity::new()
            },
        },
    );
    (r, engine)
}

fn drains(r: &mut Registry) -> bool {
    r.make_room();
    matches!(r.roots.values().next(), Some(Slot::Draining(_)))
}

#[test]
fn a_pinned_call_keeps_its_place() {
    let f = Fixture::new();
    let (mut r, call) = offered(&f);
    assert!(!drains(&mut r));
    drop(call);
    assert!(drains(&mut r));
}

#[test]
fn a_slow_answer_keeps_its_place_between_calls() {
    let f = Fixture::new();
    let (mut r, call) = offered(&f);
    let pin = call
        .book
        .enroll(Hook {
            session: "s".into(),
            agent: "main".into(),
            harness: Harness::ClaudeCode,
            action: Generation("g".into()),
        })
        .unwrap();
    let wait = call
        .book
        .wait(
            &pin,
            WaitKind::Slow,
            Instant::now() + Duration::from_secs(30),
            None,
        )
        .unwrap();
    drop(call);
    assert!(!drains(&mut r));
    let Slot::Active { engine, .. } = r.roots.values().next().unwrap() else {
        panic!()
    };
    engine.book.cancel(&pin, &wait).unwrap();
    assert!(drains(&mut r));
}
