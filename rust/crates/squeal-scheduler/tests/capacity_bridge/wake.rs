//! 032-389 seam: a submitter states a root's limits before the agent
//! thread registers it (`Wake::prepare`, set once, never marking the root
//! known), and wakes the agent (`Wake::kick`) without losing the wake.
use super::*;
use squeal_scheduler::capacity::Prepared;
use std::time::{Duration, Instant};

const LIMITS: Limits = Limits { most: 2, budget: 1 };

fn most(a: &mut Admission, now: u64) -> Option<usize> {
    let mut turn = a.turn(now);
    let grant = turn.offer(ask(Kind::Backlog, 4, 1));
    turn.finish(None);
    grant.and_then(|g| g.most)
}

#[test]
fn prepared_limits_reach_the_first_planning_turn_without_a_poll() {
    let (capacity, ex) = hosted(4);
    let wake = ex.wake();
    let mut a = capacity.register().unwrap();
    assert_eq!(wake.prepare(&a, LIMITS), Prepared::Fresh);
    assert_eq!(
        most(&mut a, 0),
        Some(2),
        "the permanent cap, not the clone's 4"
    );
    assert_eq!(ex.stats().polls, 0);
}

#[test]
fn limits_are_set_once_and_a_dropped_admission_is_gone() {
    let (capacity, mut ex) = hosted(4);
    let wake = ex.wake();
    let mut a = capacity.register().unwrap();
    assert_eq!(wake.prepare(&a, LIMITS), Prepared::Fresh);
    let other = Limits { most: 3, budget: 3 };
    assert_eq!(wake.prepare(&a, other), Prepared::Duplicate);
    // Even after the agent saw it, a later duplicate changes nothing.
    ex.poll(1);
    assert_eq!(wake.prepare(&a, other), Prepared::Duplicate);
    assert_eq!(most(&mut a, 2), Some(2));
    let b = capacity.register().unwrap();
    let root = b.root();
    assert!(wake.live(root));
    drop(b);
    assert!(!wake.live(root));
    assert!(wake.live(a.root()));
}

#[test]
fn a_prepared_root_that_drops_before_registration_refuses_the_agent() {
    let (capacity, mut ex) = hosted(4);
    let wake = ex.wake();
    let a = capacity.register().unwrap();
    let root = a.root();
    assert_eq!(wake.prepare(&a, LIMITS), Prepared::Fresh);
    drop(a);
    assert!(!ex.limits(root, LIMITS), "the agent keeps nothing");
    assert!(ex.poll(1).is_empty(), "never known: no Retired");
    assert_eq!(ex.tracked(), 0);
}

#[test]
fn a_foreign_admission_with_the_same_serial_sets_nothing() {
    let (capacity, ex) = hosted(4);
    let (foreign, _foreign_ex) = hosted(4);
    let wake = ex.wake();
    let mut mine = capacity.register().unwrap();
    let theirs = foreign.register().unwrap();
    assert_eq!(mine.root(), theirs.root(), "serials alias across pools");
    assert_eq!(wake.prepare(&theirs, LIMITS), Prepared::Gone);
    assert_eq!(most(&mut mine, 0), Some(4), "no limits on the alias");
    // A clone-only pool's admission is foreign too.
    let plain = Capacity::new(4.try_into().unwrap(), 8.try_into().unwrap());
    assert_eq!(
        wake.prepare(&plain.register().unwrap(), LIMITS),
        Prepared::Gone
    );
}

#[test]
fn prepare_marks_nothing_known_so_churn_without_polls_keeps_the_bridge_bounded() {
    let (capacity, ex) = hosted(4);
    let wake = ex.wake();
    let live = capacity.register().unwrap();
    assert_eq!(wake.prepare(&live, LIMITS), Prepared::Fresh);
    // A stalled agent: thousands of registrations prepared and dropped,
    // and no poll at all.
    for _ in 0..5_000 {
        let a = capacity.register().unwrap();
        assert_eq!(wake.prepare(&a, LIMITS), Prepared::Fresh);
        wake.kick();
        drop(a);
    }
    assert_eq!(ex.tracked(), 1, "only the live root");
    assert_eq!(ex.stats().kicks, 1, "the flag stays set: one false-to-true");
}

#[test]
fn a_known_root_leaves_one_tombstone_until_the_next_poll() {
    let (capacity, mut ex) = hosted(4);
    let a = capacity.register().unwrap();
    let root = a.root();
    assert!(
        ex.limits(root, LIMITS),
        "the agent's registration marks it known"
    );
    drop(a);
    assert_eq!(ex.tracked(), 1);
    assert_eq!(ex.poll(1), vec![Notice::Retired { root }]);
    assert_eq!(ex.tracked(), 0);
}

#[test]
fn a_kick_survives_a_poll_and_is_consumed_by_one_wait() {
    let (capacity, mut ex) = hosted(4);
    let _a = capacity.register().unwrap();
    let wake = ex.wake();
    assert!(!ex.wait(Duration::ZERO));
    wake.kick();
    // The agent may poll between the submitter's kick and its own park.
    assert!(ex.poll(1).is_empty());
    assert!(ex.wait(Duration::ZERO), "the kick is still there");
    assert!(!ex.wait(Duration::ZERO), "one wait consumed it");
    assert_eq!((ex.stats().kicks, ex.stats().wakes), (1, 0));
}

#[test]
fn an_untimed_wait_sleeps_until_a_kick() {
    let (capacity, mut ex) = hosted(4);
    let _a = capacity.register().unwrap();
    let wake = ex.wake();
    let (tx, rx) = std::sync::mpsc::channel();
    // Detached: a regression that never wakes fails below, never hangs.
    std::thread::spawn(move || tx.send(ex.wait(Duration::MAX)));
    let quiet = rx.recv_timeout(Duration::from_millis(150));
    assert!(quiet.is_err(), "no timer ended the untimed wait");
    let started = Instant::now();
    wake.kick();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(true));
    assert!(started.elapsed() < Duration::from_secs(1));
}

/// 032-591: each step of each owner settles a turn and states its catch-up,
/// also when nothing changed. That was two wakes of the agent for a step.
#[test]
fn a_step_that_changes_nothing_does_not_wake_the_agent() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let wake = ex.wake();
    ex.poll(0);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let woke = ex.wait(Duration::MAX);
        tx.send((woke, ex.stats().empty_wakes)).unwrap();
    });
    for now in 1..=50 {
        a.expect_backlog(0);
        a.turn(now).finish(None);
        // Time for the agent to wake and sleep again.
        std::thread::sleep(Duration::from_millis(2));
    }
    wake.kick();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok((true, 0)));
}

/// The agent sleeps with no timer, so a change that did not wake it would
/// wait for ever.
#[test]
fn every_change_of_an_owner_ends_the_agents_sleep() {
    type Change = fn(&mut Option<Admission>);
    let changes: [(&str, Change); 5] = [
        ("a demand", |a| {
            most(a.as_mut().unwrap(), 1);
        }),
        ("catch-up that comes soon", |a| {
            a.as_ref().unwrap().expect_backlog(3)
        }),
        ("a lint demand", |a| {
            a.as_ref().unwrap().analysis().offer(1);
        }),
        ("a lint worker without a permit", |a| {
            drop(a.as_ref().unwrap().analysis().running_edit())
        }),
        ("the end of the owner", |a| drop(a.take())),
    ];
    for (name, change) in changes {
        let (capacity, mut ex) = hosted(4);
        let mut a = capacity.register();
        ex.limits(a.as_ref().unwrap().root(), LIMITS);
        ex.poll(0);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(ex.wait(Duration::MAX)));
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
        change(&mut a);
        let woke = rx.recv_timeout(Duration::from_secs(5));
        assert_eq!(woke, Ok(true), "{name}");
    }
}
