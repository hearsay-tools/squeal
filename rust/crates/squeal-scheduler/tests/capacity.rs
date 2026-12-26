use squeal_scheduler::capacity::Capacity;
use squeal_scheduler::*;

fn pool(limit: usize) -> Capacity {
    Capacity::new(limit.try_into().unwrap(), 8.try_into().unwrap())
}

fn ask(kind: Kind, want: usize, least: usize) -> Ask {
    Ask {
        lane: Lane(0),
        kind,
        want,
        least,
        pool: PoolAsk::of(kind),
    }
}

fn work(path: u32) -> Work {
    Work::new(
        FileId { project: 0, path },
        format!("key-{path}"),
        1,
        Lane(0),
    )
}

#[test]
fn last_slot_is_reserved_before_launch_and_released_on_no_tier() {
    let capacity = pool(1);
    let mut a = capacity.register().unwrap();
    let mut b = capacity.register().unwrap();
    let request = ask(Kind::Backlog, 2, 1);
    let mut launching = a.turn(0);
    assert_eq!(launching.offer(request).unwrap().workers, 1);
    let mut racing = b.turn(0);
    assert!(racing.offer(request).is_none());
    let wake = racing.finish(None).retry_at.unwrap();
    assert!(wake > 0 && wake <= 25);
    launching.finish(None);
    let mut retry = b.turn(wake);
    assert_eq!(retry.offer(request).unwrap().workers, 1);
}

#[test]
fn multiple_real_asks_and_rounding_retain_only_the_actual_allocation() {
    let capacity = pool(5);
    let mut a = capacity.register().unwrap();
    let mut b = capacity.register().unwrap();
    let mut planner = Scheduler::new(Policy::new(1, 10, None));
    for (group, width) in [(0, 6), (1, 2)] {
        let mut policy = Group::slow(Moment::Pause, 3);
        policy.workers_per_file = width;
        planner.configure_group(group, policy);
        for path in 0..3 {
            let mut w = work(group * 3 + path);
            w.group = Some(group);
            planner.enqueue(0, w, Origin::Backlog);
        }
    }
    planner.set_idle(true);
    let mut turn = a.turn(0);
    let mut asks = vec![];
    let Step::Start(tier) = planner.step(0, |q| {
        let grant = turn.offer(q);
        asks.push((q.least, grant.map(|g| (g.workers, g.full_width))));
        grant
    }) else {
        panic!("the second group fits")
    };
    assert_eq!(asks, [(6, None), (2, Some((5, Some(5))))]);
    assert_eq!(tier.allocation, Allocation::Local(4));
    assert_eq!(turn.finish(Some(&tier)).unsatisfiable.unwrap().least, 6);
    let mut peer = b.turn(1);
    assert_eq!(peer.offer(ask(Kind::Backlog, 5, 1)).unwrap().workers, 1);
    peer.finish(None);
    // Neither cancellation nor a terminal event authorizes a release.
    a.turn(2).finish(Some(&tier));
    assert_eq!(capacity.usage().local, 4);
    a.turn(3).finish(None); // successful result ack
    assert_eq!(capacity.usage().local, 0);
}

#[test]
fn alternative_offers_share_a_high_water_mark_until_the_step_chooses() {
    let capacity = pool(6);
    let mut a = capacity.register().unwrap();
    let mut b = capacity.register().unwrap();
    let mut turn = a.turn(0);
    for (want, expected) in [(2, 2), (5, 5), (1, 5)] {
        let grant = turn.offer(ask(Kind::Backlog, want, 1)).unwrap();
        assert_eq!(grant.workers, want);
        assert_eq!(capacity.usage().reserved, expected);
    }
    let mut peer = b.turn(0);
    assert_eq!(peer.offer(ask(Kind::Backlog, 6, 1)).unwrap().workers, 1);
    assert_eq!(capacity.usage().reserved, 6);
    turn.finish(None);
    assert_eq!(capacity.usage().reserved, 1);
    peer.finish(None);
    assert_eq!(capacity.usage(), Default::default());
}

fn denied(admission: &mut capacity::Admission, now: u64, request: Ask) {
    let mut turn = admission.turn(now);
    assert!(turn.offer(request).is_none());
    assert_eq!(turn.finish(None).retry_at, Some(now + 25));
}

#[test]
fn edits_bypass_asks_and_denied_batches_still_cost_cpu_through_ack() {
    let capacity = pool(1);
    let mut edit = capacity.register().unwrap();
    let mut batch = capacity.register().unwrap();
    let mut peer = capacity.register().unwrap();
    let mut planner = Scheduler::new(Policy::new(2, 4, None));
    let mut promoted = Scheduler::new(Policy::new(2, 4, None));
    for path in 0..2 {
        planner.enqueue(0, work(path), Origin::Edit);
        promoted.enqueue(0, work(path), Origin::Backlog);
    }
    promoted.promote(0, &[work(0).id, work(1).id], 1000);
    let Step::Start(first) = planner.step(0, |_| unreachable!()) else {
        panic!()
    };
    assert_eq!(first.allocation, Allocation::Unleased);
    edit.turn(0).finish(Some(&first));
    let mut turn = batch.turn(1);
    let Step::Start(second) = promoted.step(1, |q| {
        assert_eq!(q.kind, Kind::Batch);
        assert!(turn.offer(q).is_none());
        None
    }) else {
        panic!()
    };
    assert_eq!(second.allocation, Allocation::Unleased);
    assert_eq!(turn.finish(Some(&second)).retry_at, None);
    assert_eq!(capacity.usage().unleased, 4);
    edit.turn(2).finish(None);
    assert_eq!(capacity.usage().unleased, 2);
    denied(&mut peer, 3, ask(Kind::Backlog, 1, 1));
    batch.turn(4).finish(None);
    assert!(peer.turn(28).offer(ask(Kind::Backlog, 1, 1)).is_some());
}

#[test]
fn edit_route_first_then_fifo_even_if_a_younger_peer_retries_first() {
    let capacity = pool(2);
    let mut a = capacity.register().unwrap();
    let mut b = capacity.register().unwrap();
    let mut c = capacity.register().unwrap();
    let mut d = capacity.register().unwrap();
    let wide = ask(Kind::Backlog, 2, 2);
    let narrow = ask(Kind::Turn, 1, 1);
    let urgent = ask(Kind::Batch, 1, 1);
    let mut running = a.turn(0);
    running.offer(wide).unwrap();
    denied(&mut b, 1, wide);
    denied(&mut c, 2, narrow);
    denied(&mut d, 3, urgent);
    running.finish(None);
    denied(&mut b, 26, wide);
    let mut promoted = d.turn(28);
    promoted.offer(urgent).unwrap();
    denied(&mut c, 29, narrow); // leave room for b to get both
    promoted.finish(None);
    denied(&mut c, 54, narrow);
    b.turn(55).offer(wide).unwrap();
    denied(&mut b, 56, wide); // rejoins behind c
    c.turn(79).offer(narrow).unwrap();
}

#[test]
fn impossible_minimum_never_queues_and_stalled_waiters_expire_not_grants() {
    let capacity = pool(1);
    let mut a = capacity.register().unwrap();
    let mut b = capacity.register().unwrap();
    let mut c = capacity.register().unwrap();
    let mut impossible = b.turn(0);
    assert!(impossible.offer(ask(Kind::Slow, 3, 3)).is_none());
    let decision = impossible.finish(None);
    assert_eq!(decision.retry_at, None);
    assert_eq!(decision.unsatisfiable.unwrap().least, 3);
    let one = ask(Kind::Slow, 1, 1);
    let mut launch = a.turn(1);
    launch.offer(one).unwrap();
    denied(&mut b, 1, one);
    denied(&mut c, 251, one); // b expired but a is still launching
    denied(&mut b, 252, one);
    launch.finish(None);
    denied(&mut b, 277, one);
    c.turn(278).finish(None); // no ask this step: withdraw interest
    b.turn(302).offer(one).unwrap();
}

#[test]
fn panic_shutdown_and_registration_reuse_do_not_leak_or_release_a_peer() {
    let capacity = Capacity::new(2.try_into().unwrap(), 2.try_into().unwrap());
    let one = ask(Kind::Backlog, 1, 1);
    let mut peer = capacity.register().unwrap();
    let mut launching = peer.turn(0);
    launching.offer(one).unwrap();
    for panic_after_launch in [false, true] {
        let pool = capacity.clone();
        let panic = std::thread::spawn(move || {
            let mut slot = pool.register().unwrap();
            assert!(pool.register().is_none());
            let mut planner = Scheduler::new(Policy::new(1, 1, None));
            planner.enqueue(0, work(0), Origin::Backlog);
            let mut turn = slot.turn(0);
            let Step::Start(tier) = planner.step(0, |q| turn.offer(q)) else {
                panic!()
            };
            if panic_after_launch {
                turn.finish(Some(&tier));
                assert_eq!(pool.usage().local, 1);
            }
            panic!("owner failed")
        })
        .join()
        .unwrap_err();
        assert_eq!(panic.downcast_ref::<&str>(), Some(&"owner failed"));
        assert_eq!(capacity.usage().reserved, 1);
        assert_eq!(capacity.usage().local, 0);
    }
    let mut replacement = capacity.register().unwrap();
    denied(&mut replacement, 10, ask(Kind::Backlog, 2, 2));
    drop(replacement);
    let mut fresh = capacity.register().unwrap();
    fresh.turn(11).offer(one).unwrap();
    launching.finish(None);
    assert_eq!(capacity.usage(), Default::default());
}

#[test]
fn simultaneous_callers_cannot_spend_the_same_slots() {
    use std::{
        sync::{Barrier, mpsc},
        time::Duration,
    };
    let capacity = pool(3);
    let start = Barrier::new(8);
    let (send, results) = mpsc::sync_channel(8);
    let (release, gates): (Vec<_>, Vec<_>) = (0..8).map(|_| mpsc::sync_channel(1)).unzip();
    let bound = Duration::from_secs(5);
    let slots: Vec<_> = (0..8).map(|_| capacity.register().unwrap()).collect();
    std::thread::scope(|scope| {
        for (gate, mut slot) in gates.into_iter().zip(slots) {
            let (start, send) = (&start, send.clone());
            scope.spawn(move || {
                start.wait();
                let mut turn = slot.turn(0);
                let grant = turn.offer(ask(Kind::Backlog, 2, 1));
                send.send(grant.map_or(0, |g| g.workers)).unwrap();
                gate.recv_timeout(bound).unwrap();
                turn.finish(None);
            });
        }
        let offered: usize = (0..8).map(|_| results.recv_timeout(bound).unwrap()).sum();
        assert_eq!(offered, 3);
        assert_eq!(capacity.usage().reserved, 3);
        for tx in release {
            tx.send(()).unwrap();
        }
    });
    assert_eq!(capacity.usage(), Default::default());
}

#[test]
fn narrow_batch_grant_is_not_a_lease_when_the_planner_falls_back() {
    let capacity = pool(1);
    for first in [Placement::Local, Placement::Remote(Some(4))] {
        let mut slot = capacity.register().unwrap();
        let mut planner = Scheduler::new(Policy::new(2, 20, Some(12_000)));
        let mut ids = Vec::new();
        for path in 0..6 {
            let mut w = work(path);
            w.duration_ms = Some(2_000);
            if path < 4 {
                w.promoted_placement = first;
            }
            ids.push(w.id);
            planner.enqueue(0, w, Origin::Backlog);
        }
        planner.promote(0, &ids, 1000);
        let mut turn = slot.turn(0);
        let Step::Start(tier) = planner.step(0, |q| turn.offer(q)) else {
            panic!()
        };
        assert_eq!(capacity.usage().reserved, 1);
        turn.finish(Some(&tier));
        let usage = capacity.usage();
        assert_eq!((usage.local, usage.reserved), (0, 0));
        if first == Placement::Local {
            assert_eq!(tier.allocation, Allocation::Unleased);
            assert_eq!(usage.unleased, 2);
        } else {
            assert_eq!(tier.allocation, Allocation::Remote(Some(4)));
            assert_eq!(usage.unleased, 0);
        }
    }
}

/// The permits of files that ended go to others while the run goes on, and
/// come back only by a new ask (011 C10, 032-777).
#[test]
fn a_runs_tail_returns_its_permits_once() {
    let capacity = pool(4);
    let mut a = capacity.register().unwrap();
    let mut b = capacity.register().unwrap();
    let mut planner = Scheduler::new(Policy::new(4, 4, None));
    for path in 0..4 {
        planner.enqueue(0, work(path), Origin::Backlog);
    }
    let mut turn = a.turn(0);
    let Step::Start(tier) = planner.step(0, |q| turn.offer(q)) else {
        panic!()
    };
    turn.finish(Some(&tier));
    a.tail(tier.id, 4);
    assert_eq!(capacity.usage().local, 4);
    denied(&mut b, 1, ask(Kind::Backlog, 4, 1));
    for path in 0..3 {
        planner.file_ended(2, tier.id, work(path).id);
    }
    a.tail(tier.id, planner.left_of(tier.id));
    assert_eq!(capacity.usage().local, 1);
    let mut peer = b.turn(3);
    assert_eq!(peer.offer(ask(Kind::Backlog, 4, 1)).unwrap().workers, 3);
    peer.finish(None);
    // Its next steps take nothing back, and one permit stays up to the ack.
    a.turn(4).finish(Some(&tier));
    a.tail(tier.id, 4);
    a.tail(tier.id, 0);
    assert_eq!(capacity.usage().local, 1);
    a.turn(5).finish(None);
    a.tail(tier.id, 1);
    assert_eq!(capacity.usage().local, 0);
}

#[test]
fn remote_releases_and_reacquires_a_local_slot_until_terminal_ack() {
    use squeal_scheduler::capacity::{Back, Entitlement};
    let capacity =
        squeal_scheduler::capacity::Capacity::new(1.try_into().unwrap(), 2.try_into().unwrap());
    let mut admission = capacity.register().unwrap();
    let works = [work(0), work(1), work(2)];
    let tier = Tier {
        id: RunId(1),
        lane: Lane(0),
        kind: Kind::Backlog,
        files: works.iter().map(|w| w.id).collect(),
        allocation: Allocation::Remote(None),
        started_at: 0,
        estimated_end: 0.0,
        deadline: None,
        pool: PoolAsk::of(Kind::Backlog),
        many: false,
    };
    admission.turn(0).finish(Some(&tier));
    let handoff = admission.handoff();
    let permit = handoff.flight(Entitlement::of(&tier, &works.iter().collect::<Vec<_>>()));
    permit.away();
    assert_eq!(permit.back(), Back::Leased(1));
    assert_eq!(capacity.usage().local, 1);
    permit.away();
    assert_eq!(capacity.usage().local, 0);
    admission.turn(1).finish(None);
    assert_eq!(permit.back(), Back::Retired, "late fallback after ack");
}

#[path = "capacity/backlog.rs"]
mod backlog;
#[path = "capacity/handoff.rs"]
mod handoff;
#[path = "capacity/order.rs"]
mod order;

#[test]
fn a_batch_ends_and_its_edit_keeps_its_own_charge() {
    let capacity = pool(3);
    let mut seat = capacity.register().unwrap();
    let mut planner = Scheduler::new(Policy::new(1, 10, None));
    planner.enqueue(0, work(0), Origin::Backlog);
    planner.promote(0, &[work(0).id], 100);
    let mut turn = seat.turn(0);
    let Step::Start(batch) = planner.step(0, |q| turn.offer(q)) else {
        panic!()
    };
    turn.finish(Some(&batch));
    planner.enqueue(1, work(1), Origin::Edit);
    let Step::Start(edit) = planner.start_beside(1, |_| None) else {
        panic!()
    };
    seat.turn(1).finish([&batch, &edit]);
    let batch_width = capacity.usage().local;
    assert_eq!(batch_width + capacity.usage().unleased, 2);
    planner.finish(batch.id, End::Completed, [(work(0).id, Report::Accepted)]);
    seat.turn(2).finish(Some(&edit));
    assert_eq!(capacity.usage().unleased, 1);
    assert_eq!(capacity.usage().local, 0);
    let mut turn = seat.turn(3);
    assert!(turn.offer(ask(Kind::Batch, 3, 3)).is_none());
    assert_eq!(turn.finish(Some(&edit)).retry_at, Some(28));
    let mut turn = seat.turn(28);
    assert_eq!(turn.offer(ask(Kind::Batch, 3, 1)).unwrap().workers, 2);
    turn.finish(Some(&edit));
    seat.turn(29).finish(None);
    assert_eq!(capacity.usage(), Default::default());
}
