//! Stage, claim and lease lifetimes over real permits (H1, shutdown/ack),
//! stale replies after slow I/O, and operation counts under 25 ms offers.

use std::sync::{Arc, Mutex};

use squeal_daemon::host_pool::agent::{QUIET_MS, RECHECK_MS};

use squeal_scheduler::capacity::Admission;
use squeal_scheduler::{Allocation, Kind, RunId, Tier};

use crate::common::{Runtime, busy_elsewhere, hold_elsewhere};
use crate::rig::*;

#[test]
fn a_claimed_lease_holds_real_permits_through_a_stalled_owner_until_the_exact_ack() {
    let rt = Runtime::new("ag-claim");
    let mut rig = Rig::new(4);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 4));
    let wait = offer(&mut a, rig.now(), backlog(3)).unwrap();
    assert!(
        wait.wait && wait.workers == 0,
        "pending, not refused: {wait:?}"
    );
    rig.round();
    assert_eq!(rig.agent.counts().staged, 1);
    // The stage is unclaimed: it is no executing weight.
    assert!(rig.agent.weights().is_empty());
    let running = launch(&mut a, rig.now() + 10, backlog(3), 3).unwrap();
    assert_eq!(running.allocation, squeal_scheduler::Allocation::Local(3));
    rig.round();
    assert_eq!(rig.agent.weights()[0].workers, 3);
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2, 3]), vec![0, 1, 2]);
    // The owner stalls far past every interest: no expiry, no release.
    for _ in 0..12 {
        rig.advance(RECHECK_MS);
        rig.round();
    }
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2, 3]), vec![0, 1, 2]);
    // Cancel, report and a failed ack keep the charge.
    a.turn(rig.now()).interrupted(Some(&running));
    rig.round();
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2]), vec![0, 1, 2]);
    ack(&mut a, rig.now());
    rig.round();
    assert!(busy_elsewhere(&rt, &[0, 1, 2]).is_empty());
    assert!(mark(&rt, "a").is_none(), "nothing held, nothing waits");
    assert!(rig.agent.weights().is_empty());
}

/// 032-551: two tiers of one worktree run at once, each on its own permits.
#[test]
fn two_running_tiers_of_one_root_release_their_permits_in_either_order() {
    for first in [0, 1] {
        let rt = Runtime::new("ag-two");
        let mut rig = Rig::new(4);
        let mut a = rig.admit();
        rig.register(&a, &rt, config("a", 4));
        let mut running: Vec<Tier> = vec![];
        for id in [1, 2] {
            let look = |a: &mut Admission, now| {
                let mut turn = a.turn(now);
                let workers = turn.offer(backlog(2)).map_or(0, |g| g.workers);
                let tier = (workers > 0).then(|| Tier {
                    id: RunId(id),
                    ..tier(Kind::Backlog, Allocation::Local(workers), 2)
                });
                turn.finish(running.iter().chain(&tier));
                tier
            };
            assert!(look(&mut a, rig.now()).is_none(), "staged first");
            rig.round();
            running.extend(look(&mut a, rig.now()));
            assert_eq!(running.len(), id as usize);
            rig.round();
        }
        assert_eq!(rig.agent.weights()[0].workers, 4);
        assert_eq!(busy_elsewhere(&rt, &[0, 1, 2, 3]), vec![0, 1, 2, 3]);
        a.turn(rig.now()).interrupted([&running[1 - first]]);
        rig.round();
        assert_eq!(rig.agent.weights()[0].workers, 2);
        assert_eq!(busy_elsewhere(&rt, &[0, 1, 2, 3]).len(), 2);
        ack(&mut a, rig.now());
        rig.round();
        assert!(busy_elsewhere(&rt, &[0, 1, 2, 3]).is_empty());
    }
}

#[test]
fn an_unclaimed_stage_expires_on_the_agents_own_deadline_without_an_owner_call() {
    let rt = Runtime::new("ag-expiry");
    let mut rig = Rig::new(4);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 4));
    let offered = rig.now();
    offer(&mut a, offered, backlog(2));
    let round = rig.round();
    assert_eq!(busy_elsewhere(&rt, &[0, 1]), vec![0, 1]);
    assert_eq!(round.next, Some(offered + 250), "the interest expiry");
    // The owner never steps again. The agent wakes at its own deadline.
    rig.advance(249);
    assert_eq!(rig.round().next, Some(offered + 250));
    assert_eq!(busy_elsewhere(&rt, &[0, 1]), vec![0, 1]);
    rig.advance(1);
    let round = rig.round();
    assert!(busy_elsewhere(&rt, &[0, 1]).is_empty());
    assert!(mark(&rt, "a").is_none());
    assert_eq!(round.next, None, "nothing left to wake for");
    assert_eq!(rig.agent.stats().releases, 1);
    // A fresh offer is a new demand, never the old stage revived.
    assert!(offer(&mut a, rig.now(), backlog(2)).unwrap().wait);
    rig.round();
    assert_eq!(rig.agent.counts().staged, 2);
}

#[test]
fn a_reply_after_slow_io_is_stale_and_its_permits_close_at_once() {
    let rt = Runtime::new("ag-slow");
    let mut rig = Rig::new(4);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 4));
    offer(&mut a, rig.now(), backlog(2));
    // The look takes 400 ms: the demand lapsed before the reply.
    rig.during_io(400, || ());
    let round = rig.round();
    let counts = rig.agent.counts();
    assert_eq!((counts.staged, counts.stale_stages), (1, 1));
    assert!(busy_elsewhere(&rt, &[0, 1]).is_empty());
    assert!(mark(&rt, "a").is_none());
    // The bridge's withdrawal of that generation finds nothing to do.
    assert!(round.next.is_some_and(|n| n <= rig.now()));
    rig.round();
    assert_eq!(rig.agent.counts().looks, 1);
    assert_eq!(rig.agent.tracked(), 1, "only the root");
}

#[test]
fn a_demand_replaced_during_a_refused_look_is_withdrawn_and_the_new_one_looks_next() {
    let rt = Runtime::new("ag-replace");
    let mut rig = Rig::new(4);
    let holder = hold_elsewhere(&rt, &[0, 1]);
    let a = Arc::new(Mutex::new(rig.admit()));
    rig.register(&a.lock().unwrap(), &rt, config("a", 2));
    offer(&mut a.lock().unwrap(), rig.now(), backlog(2));
    let (owner, at) = (a.clone(), rig.now() + 30);
    // Mid-look the owner asks for one worker instead: the old reply is stale.
    rig.during_io(30, move || {
        offer(&mut owner.lock().unwrap(), at, backlog(1));
    });
    let round = rig.round();
    let counts = rig.agent.counts();
    assert_eq!((counts.busy, counts.stale_refusals), (1, 1));
    // The stale want left the mark at once (no other purpose refused).
    assert!(mark(&rt, "a").is_none());
    assert!(round.next.is_some_and(|n| n <= rig.now()), "{round:?}");
    rig.round();
    assert_eq!(rig.agent.counts().busy, 2);
    assert_eq!(mark(&rt, "a").unwrap().0, 1, "the new want");
    holder.kill();
}

#[test]
fn repeated_25ms_offers_cost_no_io_between_two_second_rechecks() {
    let rt = Runtime::new("ag-cadence");
    let mut rig = Rig::new(4);
    let holder = hold_elsewhere(&rt, &[0, 1]);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 2));
    let start = rig.now();
    let mut next = Some(start);
    let mut owner_turns = 0;
    while rig.now() <= start + 4_000 {
        let refused = offer(&mut a, rig.now(), backlog(2));
        assert!(refused.is_none_or(|g| g.workers == 0), "{refused:?}");
        owner_turns += 1;
        if rig.agent.wait(std::time::Duration::ZERO) || next.is_some_and(|n| n <= rig.now()) {
            next = rig.round().next;
        }
        rig.advance(25);
    }
    let (counts, io, stats) = (rig.agent.counts(), rig.agent.io(), rig.agent.stats());
    eprintln!(
        "4 s, 25 ms offers: owner turns {owner_turns}, rounds {}, looks {}, mark reads {}, \
         takes {}, mark writes {}, generations {}, wakes {}",
        counts.rounds,
        counts.looks,
        io.mark_reads,
        io.takes,
        io.mark_writes,
        stats.generations,
        stats.wakes
    );
    assert_eq!(owner_turns, 161);
    assert_eq!(
        stats.generations, 1,
        "identical demand keeps one generation"
    );
    assert_eq!(counts.looks, 3, "one look and a recheck every 2 s");
    assert_eq!(io.mark_reads, counts.looks);
    assert_eq!(io.takes, counts.looks);
    // Rounds without I/O follow the interest expiry (about 4 a second).
    assert!(counts.rounds <= 4 * 4 + 4, "{counts:?}");
    let _ = QUIET_MS;
    holder.kill();
}
