//! Bounds and cadence: churn while the agent stalls in I/O, churn from many
//! threads, 25 ms owner polling, and a submission between round and park.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use squeal_daemon::host_pool::thread::{Health, Submitted};

use crate::common::{Runtime, hold_elsewhere, worktree};
use crate::rig::{backlog, config, offer};
use crate::threaded::{Gate, Threaded};

#[test]
fn churn_while_the_agent_stalls_in_io_keeps_the_queue_bounded_and_owners_free() {
    let rt = Runtime::new("th-stall");
    let t = Threaded::new(4, false);
    let mut a = t.admit();
    t.register(&a, &rt, config("a", 2));
    assert!(t.until(2_000, |t| t.snapshot().counts.registrations == 1));
    let (stall, inside) = (Gate::default(), Gate::default());
    let (s, i) = (stall.clone(), inside.clone());
    t.in_io.arm(move || {
        i.open();
        s.pass();
    });
    assert!(offer(&mut a, t.now(), backlog(2)).unwrap().wait);
    inside.pass();
    let kicks = t.snapshot().stats.kicks;
    let started = Instant::now();
    for n in 0..3_000 {
        let b = t.admit();
        let id = format!("c{n}");
        assert_eq!(t.register(&b, &rt, config(&id, 2)), Submitted::Queued);
        assert!(t.host().queued() <= 1, "pruned at every submission");
        assert!(offer(&mut a, t.now(), backlog(2)).unwrap().wait);
        drop(b);
    }
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "no owner waited"
    );
    stall.open();
    let rounds = t.snapshot().rounds;
    assert!(t.until(2_000, |t| t.host().queued() == 0
        && t.snapshot().rounds > rounds + 1));
    let s = t.snapshot();
    assert_eq!(
        s.counts.registrations, 1,
        "only a reached the driver: {s:?}"
    );
    assert!(
        s.stats.kicks <= kicks + 2,
        "the kick stays set while stalled: {s:?}"
    );
    assert!(rt.mark_path("c2999").metadata().is_err());
}

#[test]
fn concurrent_churn_from_many_threads_leaves_nothing_behind() {
    let rt = Runtime::new("th-churn");
    let mut t = Threaded::new(4, false);
    std::thread::scope(|scope| {
        for w in 0..4 {
            let (t, rt) = (&t, &rt);
            scope.spawn(move || {
                for n in 0..150 {
                    let mut a = t.admit();
                    let id = format!("w{w}-{n}");
                    assert_eq!(t.register(&a, rt, config(&id, 2)), Submitted::Queued);
                    if let Some(tier) = crate::rig::launch(&mut a, t.now(), backlog(1), 1) {
                        crate::rig::ack(&mut a, t.now());
                        drop(tier);
                    }
                }
            });
        }
    });
    assert!(t.until(3_000, |t| t.snapshot().tracked == 0
        && t.host().queued() == 0));
    assert_eq!(t.finish(2_000), Ok(Health::Ended));
    for w in 0..4 {
        for n in 0..150 {
            assert!(rt.mark_path(&format!("w{w}-{n}")).metadata().is_err());
        }
    }
}

#[test]
fn owners_polling_every_25_ms_cost_no_rounds_between_rechecks() {
    let rt = Runtime::new("th-cadence");
    let t = Threaded::new(4, false);
    let holder = hold_elsewhere(&rt, &[0, 1]);
    let mut a = t.admit();
    t.register(&a, &rt, config("a", 2));
    assert!(t.until(2_000, |t| t.snapshot().counts.registrations == 1));
    let before = t.snapshot();
    let mut turns = 0;
    let end = Instant::now() + Duration::from_millis(2_300);
    while Instant::now() < end {
        // Pending, then refused (`None`): never a grant.
        assert_eq!(
            offer(&mut a, t.now(), backlog(2)).map_or(0, |g| g.workers),
            0
        );
        turns += 1;
        std::thread::sleep(Duration::from_millis(25));
    }
    let after = t.snapshot();
    let (rounds, looks) = (
        after.rounds - before.rounds,
        after.counts.looks - before.counts.looks,
    );
    assert!(turns > 50, "{turns}");
    assert!(
        (1..=3).contains(&looks),
        "a look, a recheck at 2 s: {looks}"
    );
    // About four a second: the parks end at the interest deadline the
    // renewals then moved, never once per owner turn.
    assert!(
        rounds <= 16,
        "{rounds} rounds for {turns} owner turns: {after:?}"
    );
    assert!(
        after.io.mark_writes - before.io.mark_writes <= looks + 1,
        "{after:?}"
    );
    holder.kill();
}

#[test]
fn a_submission_between_round_and_park_is_served_at_once() {
    let rt = Runtime::new("th-race");
    let t = Threaded::new(4, false);
    let holder = hold_elsewhere(&rt, &[0, 1]);
    let mut a = t.admit();
    t.register(&a, &rt, config("a", 2));
    assert!(t.until(2_000, |t| t.snapshot().counts.registrations == 1));
    let b = t.admit();
    let kept = Arc::new(Mutex::new(None));
    let (host, k, wt) = (
        t.host.clone().unwrap(),
        kept.clone(),
        worktree(&rt, config("b", 2)),
    );
    // a's refusal names a 2 s recheck: the thread reads its clock to size
    // that park, and b is submitted right then, after the round took the
    // queue and before the thread sleeps.
    t.before_park.arm(move || {
        let submitted = host.register(&b, wt);
        *k.lock().unwrap() = Some((b, submitted, Instant::now()));
    });
    assert!(offer(&mut a, t.now(), backlog(2)).unwrap().wait);
    assert!(t.until(1_000, |t| t.snapshot().counts.registrations == 2));
    let (_b, submitted, at) = kept.lock().unwrap().take().expect("the hook ran");
    assert_eq!(submitted, Submitted::Queued);
    // The park it was sizing would end at a's 250 ms interest deadline at
    // the earliest: the kick made it return at once instead.
    assert!(
        at.elapsed() < Duration::from_millis(150),
        "{:?}",
        at.elapsed()
    );
    holder.kill();
}
