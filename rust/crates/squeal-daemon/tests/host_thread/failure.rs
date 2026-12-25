//! Failure ownership: a panic anywhere on the thread keeps every permit
//! until the process exits, grants nothing new and refuses submissions.

use squeal_daemon::host_pool::agent::Agent;
use squeal_daemon::host_pool::thread::{Health, Submitted};
use squeal_scheduler::Allocation;

use crate::common::{Runtime, busy_elsewhere};
use crate::rig::{ack, backlog, config, offer};
use crate::threaded::{AHEAD, Threaded};

fn failed(t: &Threaded) -> Option<String> {
    match t.health() {
        Health::Failed(why) => Some(why),
        _ => None,
    }
}

/// Every offer over `ms` stays pending: no grant, no refusal.
fn pending_for(t: &Threaded, a: &mut squeal_scheduler::capacity::Admission, ms: u64) {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    while std::time::Instant::now() < end {
        let grant = offer(a, t.now(), backlog(2)).unwrap();
        assert!(grant.wait && grant.workers == 0, "{grant:?}");
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

#[test]
fn a_panic_inside_a_round_keeps_granted_permits_and_grants_nothing_new() {
    let rt = Runtime::new("th-panic");
    let mut t = Threaded::new(4, false);
    let (mut a, mut b) = (t.admit(), t.admit());
    t.register(&a, &rt, config("a", 4));
    t.register(&b, &rt, config("b", 4));
    assert!(t.until(2_000, |t| t.snapshot().counts.registrations == 2));
    let tier = t.launch(&mut a, backlog(2), 2, 2_000).expect("served");
    assert_eq!(tier.allocation, Allocation::Local(2));
    assert!(t.until(1_000, |t| t.snapshot().stats.claims == 1));
    t.in_io.arm(|| panic!("injected I/O panic"));
    assert!(offer(&mut b, t.now(), backlog(2)).unwrap().wait);
    assert!(t.until(2_000, |t| failed(t).is_some()));
    assert!(failed(&t).unwrap().contains("injected"));
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2, 3]).len(), 2, "a's lease");
    pending_for(&t, &mut b, 600);
    // The settled lease is never released now: fail closed.
    ack(&mut a, t.now());
    drop(a);
    pending_for(&t, &mut b, 300);
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2, 3]).len(), 2);
    let c = t.admit();
    assert_eq!(t.register(&c, &rt, config("c", 4)), Submitted::Closed);
    assert!(matches!(t.finish(1_000), Ok(Health::Failed(_))));
    assert_eq!(
        busy_elsewhere(&rt, &[0, 1, 2, 3]).len(),
        2,
        "forgotten at teardown: held until the process exits"
    );
}

#[test]
fn a_stage_installed_before_the_failure_is_claimed_on_its_held_permits() {
    let rt = Runtime::new("th-staged");
    let t = Threaded::new(4, false);
    let (mut a, mut b) = (t.admit(), t.admit());
    t.register(&a, &rt, config("a", 4));
    t.register(&b, &rt, config("b", 4));
    assert!(t.until(2_000, |t| t.snapshot().counts.registrations == 2));
    // Warm up: the permit files and both marks exist, so a look is quick.
    for x in [&mut a, &mut b] {
        t.launch(x, backlog(2), 2, 2_000).expect("served");
        ack(x, t.now());
    }
    assert!(t.until(1_000, |t| t.snapshot().stats.releases >= 2));
    // Within one interest: a is staged, then the next round panics. The offer's
    // clock is ahead, so that a busy machine does all this before the deadline.
    let staged = t.snapshot().counts.staged;
    let offered = std::time::Instant::now();
    assert!(offer(&mut a, t.now() + AHEAD, backlog(2)).unwrap().wait);
    assert!(t.until(AHEAD, |t| t.snapshot().counts.staged == staged + 1));
    t.in_round.arm(|| panic!("injected round panic"));
    b.expect_backlog(1);
    assert!(t.until(AHEAD, |t| failed(t).is_some()));
    let tier = crate::rig::launch(&mut a, t.now(), backlog(2), 2);
    let late = offered.elapsed();
    let tier = tier.unwrap_or_else(|| panic!("no claim {late:?} after: {:?}", t.snapshot()));
    assert_eq!(tier.allocation, Allocation::Local(2));
    assert_eq!(
        busy_elsewhere(&rt, &[0, 1, 2, 3]).len(),
        2,
        "backed by held permits"
    );
    pending_for(&t, &mut b, 300);
}

#[test]
fn a_panicking_factory_fails_closed() {
    let rt = Runtime::new("th-factory");
    let mut t = Threaded::with(4, false, |_, _, _| -> Agent { panic!("no agent") });
    assert!(t.until(2_000, |t| failed(t).is_some()));
    assert_eq!(failed(&t).unwrap(), "no agent");
    let mut a = t.admit();
    assert_eq!(t.register(&a, &rt, config("a", 2)), Submitted::Closed);
    let grant = offer(&mut a, t.now(), backlog(2)).unwrap();
    assert_eq!(grant.most, Some(4), "no limits from a closed submission");
    pending_for(&t, &mut a, 300);
    assert!(matches!(t.finish(1_000), Ok(Health::Failed(_))));
}

struct Bomb;

impl Drop for Bomb {
    fn drop(&mut self) {
        panic!("a payload whose drop panics");
    }
}

#[test]
fn a_panic_payload_that_panics_when_dropped_is_contained() {
    let mut t = Threaded::with(4, false, |_, _, _| -> Agent { std::panic::panic_any(Bomb) });
    assert!(t.until(2_000, |t| failed(t).is_some()));
    assert_eq!(failed(&t).unwrap(), "the host agent panicked");
    assert!(matches!(t.finish(1_000), Ok(Health::Failed(_))));
}
