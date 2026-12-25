//! Registration before planning, late and duplicate submissions, deadlines,
//! idle parking and stop.

use squeal_daemon::host_pool::thread::{Health, Submitted};
use squeal_scheduler::Allocation;
use squeal_scheduler::capacity::Capacity;

use crate::common::{Runtime, busy_elsewhere};
use crate::rig::{ack, backlog, config, mark, offer};
use crate::threaded::{AHEAD, Threaded};

#[test]
fn limits_reach_the_first_planning_turn_before_the_thread_registers() {
    let rt = Runtime::new("th-limits");
    let t = Threaded::new(4, true);
    let mut a = t.admit();
    assert_eq!(t.register(&a, &rt, config("a", 2)), Submitted::Queued);
    // The factory has not even run: no round, no driver registration.
    assert_eq!(t.health(), Health::Starting);
    let pending = offer(&mut a, t.now(), backlog(4)).unwrap();
    assert!(pending.wait, "{pending:?}");
    assert_eq!(pending.most, Some(2), "the host cap, not the clone's 4");
    t.gate.open();
    let tier = t.launch(&mut a, backlog(4), 4, 2_000).expect("staged");
    assert_eq!(tier.allocation, Allocation::Local(2));
    assert_eq!(t.snapshot().counts.registrations, 1);
    ack(&mut a, t.now());
}

#[test]
fn a_late_or_duplicate_submission_keeps_and_changes_nothing() {
    let rt = Runtime::new("th-late");
    let t = Threaded::new(4, true);
    let gone = t.admit();
    assert_eq!(t.register(&gone, &rt, config("gone", 2)), Submitted::Queued);
    // Its Admission drops before the stalled thread takes it.
    drop(gone);
    let mut a = t.admit();
    assert_eq!(t.register(&a, &rt, config("a", 2)), Submitted::Queued);
    assert_eq!(t.host().queued(), 1, "the retired root was pruned");
    assert_eq!(t.register(&a, &rt, config("a", 3)), Submitted::Dropped);
    t.gate.open();
    assert!(t.until(2_000, |t| t.snapshot().counts.registrations == 1));
    assert_eq!(t.register(&a, &rt, config("a", 3)), Submitted::Dropped);
    let pending = offer(&mut a, t.now(), backlog(4)).unwrap();
    assert_eq!(pending.most, Some(2), "a duplicate never changes limits");
    let foreign = Capacity::new(4.try_into().unwrap(), 4.try_into().unwrap());
    let _first = foreign.register().unwrap();
    let alias = foreign.register().unwrap();
    assert_eq!(alias.root(), a.root(), "serials alias across pools");
    let x = crate::common::worktree(&rt, config("x", 2));
    assert_eq!(t.host().register(&alias, x), Submitted::Dropped);
    assert_eq!(t.snapshot().counts.registrations, 1);
    assert!(rt.mark_path("gone").metadata().is_err());
    assert!(rt.mark_path("x").metadata().is_err());
}

#[test]
fn an_unclaimed_stage_lapses_on_the_round_deadline_without_an_owner_call() {
    let rt = Runtime::new("th-expiry");
    let t = Threaded::new(4, false);
    let mut a = t.admit();
    t.register(&a, &rt, config("a", 2));
    assert!(t.until(2_000, |t| t.snapshot().counts.registrations == 1));
    // One offer, never renewed. Its clock is ahead, so that a busy machine
    // still sees the stage before the deadline.
    let deadline = t.now() + AHEAD + 250;
    assert!(offer(&mut a, t.now() + AHEAD, backlog(2)).unwrap().wait);
    assert!(t.until(AHEAD, |t| t.snapshot().counts.staged == 1));
    let grant = || mark(&rt, "a").map_or(0, |(_, grant, _)| grant);
    assert_eq!(grant(), 2, "the stage holds both");
    // 250 ms of interest, then the agent releases the stage at the
    // deadline it named, with no owner call.
    assert!(t.until(2 * AHEAD, |t| t.snapshot().stats.releases == 1));
    assert!(t.now() >= deadline, "released too soon");
    assert_eq!(grant(), 0);
    assert!(busy_elsewhere(&rt, &[0, 1]).is_empty());
    let s = t.snapshot();
    assert!(s.rounds <= 10, "{s:?}");
    assert_eq!(s.stats.claims, 0);
}

#[test]
fn an_idle_thread_parks_with_no_timer_and_runs_no_rounds() {
    let rt = Runtime::new("th-idle");
    let t = Threaded::new(4, false);
    let a = t.admit();
    t.register(&a, &rt, config("a", 2));
    assert!(t.until(2_000, |t| t.snapshot().counts.registrations == 1));
    assert!(t.until(1_000, |t| {
        t.snapshot().last.is_some_and(|r| r.next.is_none())
    }));
    let before = t.snapshot();
    std::thread::sleep(std::time::Duration::from_millis(400));
    let after = t.snapshot();
    assert_eq!(after.rounds, before.rounds, "no timer churn while idle");
    assert!(
        after.untimed >= 1 && after.parks == before.parks,
        "{after:?}"
    );
}

#[test]
fn stop_refuses_later_submissions_but_registers_queued_ones_and_drains() {
    let rt = Runtime::new("th-stop");
    let mut t = Threaded::new(4, true);
    let mut a = t.admit();
    let b = t.admit();
    assert_eq!(t.register(&a, &rt, config("a", 2)), Submitted::Queued);
    t.host().stop();
    assert_eq!(t.register(&b, &rt, config("b", 2)), Submitted::Closed);
    let unprepared = offer(&mut t.capacity.register().unwrap(), t.now(), backlog(4)).unwrap();
    assert_eq!(unprepared.most, Some(4), "a closed submission sets nothing");
    t.gate.open();
    assert!(t.until(2_000, |t| t.snapshot().counts.registrations == 1));
    assert_eq!(t.health(), Health::Draining);
    // Still serving while it drains: a lease, held through the ack.
    let tier = t.launch(&mut a, backlog(2), 2, 2_000).expect("served");
    assert_eq!(tier.allocation, Allocation::Local(2));
    assert!(t.finish(100).is_err(), "a live lease: not safe to join");
    assert_eq!(busy_elsewhere(&rt, &[0, 1]), vec![0, 1]);
    ack(&mut a, t.now());
    drop((a, b));
    assert_eq!(t.finish(2_000), Ok(Health::Ended));
    assert!(busy_elsewhere(&rt, &[0, 1]).is_empty());
    assert!(rt.mark_path("a").metadata().is_err(), "the mark is cleared");
}

#[test]
fn a_quarantined_admission_keeps_the_lease_and_the_thread() {
    let rt = Runtime::new("th-fence");
    let mut t = Threaded::new(4, false);
    let mut a = t.admit();
    t.register(&a, &rt, config("a", 2));
    t.launch(&mut a, backlog(2), 2, 2_000).expect("served");
    // A failed fence keeps the Admission: no ack, no drop.
    assert!(t.finish(200).is_err());
    assert!(t.finish(200).is_err(), "asking again is still bounded");
    assert_eq!(t.health(), Health::Draining);
    assert!(t.snapshot().tracked > 0);
    assert_eq!(busy_elsewhere(&rt, &[0, 1]), vec![0, 1]);
    std::mem::forget(a);
}
