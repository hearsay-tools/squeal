//! 032-361: a dispatch's local permits through away and back (research
//! `beta-5-r6-routing.md` G1 to G3 and G6, review H6).
use super::*;
use squeal_scheduler::capacity::{Admission, Back, Entitlement, Handoff, Permit, Usage};

fn tier(id: u64, kind: Kind, allocation: Allocation, works: &[Work]) -> Tier {
    Tier {
        id: RunId(id),
        lane: Lane(0),
        kind,
        files: works.iter().map(|w| w.id).collect(),
        allocation,
        started_at: 0,
        estimated_end: 0.0,
        deadline: None,
        pool: PoolAsk::of(kind),
        many: false,
    }
}

fn files(n: u32, min: usize, max: usize) -> Vec<Work> {
    (0..n)
        .map(|i| Work {
            min_workers: min,
            max_workers: max,
            ..work(i)
        })
        .collect()
}

fn flight(handoff: &Handoff, tier: &Tier, works: &[Work]) -> Permit {
    let works = works.iter().collect::<Vec<_>>();
    handoff.flight(Entitlement::of(tier, &works))
}

/// A peer holding `n` local slots through its own offer and finish.
fn hold(capacity: &Capacity, n: usize, now: u64) -> (Admission, Tier) {
    let mut seat = capacity.register().unwrap();
    let works = files(n as u32, 1, 8);
    let held = tier(900, Kind::Backlog, Allocation::Local(n), &works);
    let mut turn = seat.turn(now);
    assert_eq!(turn.offer(ask(Kind::Backlog, n, n)).unwrap().workers, n);
    turn.finish(Some(&held));
    (seat, held)
}

fn usage(local: usize, reserved: usize, unleased: usize) -> Usage {
    Usage {
        local,
        reserved,
        unleased,
    }
}

#[test]
fn p1_an_unleased_edit_returns_at_once_while_a_peer_holds_every_slot() {
    let capacity = pool(2);
    let mut seat = capacity.register().unwrap();
    let works = files(2, 1, 8);
    let edit = tier(1, Kind::Edit, Allocation::Unleased, &works);
    seat.turn(0).finish(Some(&edit));
    let permit = flight(&seat.handoff(), &edit, &works);
    permit.away();
    assert_eq!(capacity.usage(), usage(0, 0, 0));
    let _peer = hold(&capacity, 2, 1);
    assert_eq!(
        permit.back(),
        Back::Unleased(2),
        "no wait behind background"
    );
    assert_eq!(capacity.usage(), usage(2, 0, 2));
    seat.turn(2).finish(Some(&edit));
    assert_eq!(capacity.usage(), usage(2, 0, 2), "settle keeps one charge");
}

#[test]
fn p2_a_local_leg_that_never_went_away_keeps_its_lease() {
    let capacity = pool(4);
    let mut seat = capacity.register().unwrap();
    let works = files(4, 1, 8);
    let backlog = tier(1, Kind::Backlog, Allocation::Local(4), &works);
    let handoff = seat.handoff();
    let mut turn = seat.turn(0);
    assert_eq!(turn.offer(ask(Kind::Backlog, 4, 1)).unwrap().workers, 4);
    // Dispatch before the turn settles.
    let permit = flight(&handoff, &backlog, &works);
    assert_eq!(permit.back(), Back::Leased(4));
    assert_eq!(capacity.usage(), usage(4, 0, 0));
    turn.finish(Some(&backlog));
    let mut peer = capacity.register().unwrap();
    let edit = tier(2, Kind::Edit, Allocation::Unleased, &works);
    peer.turn(1).finish(Some(&edit));
    assert_eq!(permit.back(), Back::Leased(4), "after settle too");
    assert_eq!(capacity.usage(), usage(4, 0, 4));
    seat.turn(2).finish(Some(&backlog));
    assert_eq!(capacity.usage(), usage(4, 0, 4));
}

#[test]
fn p3_a_remote_return_asks_its_local_runner_width_not_the_remote_grant() {
    let capacity = pool(4);
    let mut seat = capacity.register().unwrap();
    let works = files(6, 1, 2);
    let remote = tier(1, Kind::Backlog, Allocation::Remote(Some(8)), &works);
    seat.turn(0).finish(Some(&remote));
    let permit = flight(&seat.handoff(), &remote, &works);
    assert_eq!(permit.back(), Back::Leased(2));
    assert_eq!(capacity.usage(), usage(2, 0, 0));
}

#[test]
fn a_return_never_runs_below_its_minimum_and_pays_once() {
    let capacity = pool(4);
    let mut seat = capacity.register().unwrap();
    let works = files(3, 2, 4);
    let remote = tier(1, Kind::Backlog, Allocation::Remote(None), &works);
    seat.turn(0).finish(Some(&remote));
    let permit = flight(&seat.handoff(), &remote, &works);
    let (mut peer, _) = hold(&capacity, 3, 0);
    assert_eq!(permit.back(), Back::Busy, "1 free is below least 2");
    assert_eq!(capacity.usage(), usage(3, 0, 0));
    peer.turn(1).finish(None);
    assert_eq!(permit.back(), Back::Leased(3));
    assert_eq!(permit.back(), Back::Leased(3), "repeated back pays once");
    assert_eq!(capacity.usage(), usage(3, 0, 0));
    seat.turn(2).finish(Some(&remote));
    assert_eq!(capacity.usage(), usage(3, 0, 0));
    seat.turn(3).finish(None);
    assert_eq!(capacity.usage(), usage(0, 0, 0));
}

#[test]
fn a_second_away_gives_back_the_narrower_grant_it_actually_took() {
    let capacity = pool(4);
    let mut seat = capacity.register().unwrap();
    let works = files(4, 1, 8);
    let remote = tier(1, Kind::Backlog, Allocation::Remote(None), &works);
    seat.turn(0).finish(Some(&remote));
    let permit = flight(&seat.handoff(), &remote, &works);
    let (mut peer, _) = hold(&capacity, 2, 0);
    assert_eq!(permit.back(), Back::Leased(2));
    permit.away();
    permit.away();
    assert_eq!(capacity.usage(), usage(2, 0, 0), "away twice returns once");
    peer.turn(1).finish(None);
    assert_eq!(
        permit.back(),
        Back::Leased(2),
        "at most the grant it gave back"
    );
}

#[test]
fn g6_a_return_waits_in_clone_order_and_never_jumps_a_senior() {
    for (kind, first) in [(Kind::Backlog, "peer"), (Kind::Batch, "return")] {
        let capacity = pool(2);
        let (mut holder, _) = hold(&capacity, 2, 0);
        let mut senior = capacity.register().unwrap();
        let mut turn = senior.turn(0);
        assert!(turn.offer(ask(Kind::Backlog, 2, 2)).is_none());
        assert_eq!(turn.finish(None).retry_at, Some(25));
        let mut seat = capacity.register().unwrap();
        let works = files(2, 1, 8);
        let remote = tier(1, kind, Allocation::Remote(None), &works);
        seat.turn(0).finish(Some(&remote));
        let permit = flight(&seat.handoff(), &remote, &works);
        assert_eq!(permit.back(), Back::Busy);
        holder.turn(10).finish(None);
        // The return's own engine keeps stepping; that does not end its wait.
        seat.turn(11).finish(Some(&remote));
        seat.turn(12).interrupted(Some(&remote));
        if first == "peer" {
            assert_eq!(permit.back(), Back::Busy, "free, but the senior is first");
            let mut turn = senior.turn(25);
            assert_eq!(turn.offer(ask(Kind::Backlog, 2, 2)).unwrap().workers, 2);
            turn.finish(None);
            assert_eq!(permit.back(), Back::Leased(2));
        } else {
            assert_eq!(permit.back(), Back::Leased(2), "a promoted batch is urgent");
            let mut turn = senior.turn(25);
            assert!(turn.offer(ask(Kind::Backlog, 2, 2)).is_none());
            turn.finish(None);
        }
    }
}

#[test]
fn an_expired_planner_head_does_not_hold_a_polling_return() {
    let capacity = pool(2);
    let (mut holder, _) = hold(&capacity, 2, 0);
    let mut senior = capacity.register().unwrap();
    let mut turn = senior.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 2, 2)).is_none());
    turn.finish(None);
    let mut seat = capacity.register().unwrap();
    let works = files(2, 1, 8);
    let remote = tier(1, Kind::Backlog, Allocation::Remote(None), &works);
    seat.turn(0).finish(Some(&remote));
    let permit = flight(&seat.handoff(), &remote, &works);
    assert_eq!(permit.back(), Back::Busy);
    holder.turn(10).finish(None);
    assert_eq!(permit.back(), Back::Busy, "the senior's interest is live");
    // The senior never offers again. Only the returning owner's engine
    // steps (no offer), which renews nothing but moves the shared clock.
    seat.turn(249).interrupted(Some(&remote));
    assert_eq!(permit.back(), Back::Busy, "249 ms: still the senior's");
    seat.turn(251).interrupted(Some(&remote));
    assert_eq!(permit.back(), Back::Leased(2));
}

#[test]
fn a_return_that_stops_polling_loses_its_place_but_keeps_its_permit() {
    let capacity = pool(2);
    let (mut holder, _) = hold(&capacity, 2, 0);
    let mut seat = capacity.register().unwrap();
    let works = files(2, 1, 8);
    let remote = tier(1, Kind::Backlog, Allocation::Remote(None), &works);
    seat.turn(0).finish(Some(&remote));
    let permit = flight(&seat.handoff(), &remote, &works);
    assert_eq!(permit.back(), Back::Busy);
    holder.turn(10).finish(None);
    let mut peer = capacity.register().unwrap();
    let mut turn = peer.turn(20);
    assert!(
        turn.offer(ask(Kind::Backlog, 2, 1)).is_none(),
        "the return is first"
    );
    turn.finish(None);
    let mut turn = peer.turn(251);
    assert_eq!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().workers, 2);
    let held = tier(2, Kind::Backlog, Allocation::Local(2), &works);
    turn.finish(Some(&held));
    assert_eq!(permit.back(), Back::Busy, "rejoins at the tail");
    peer.turn(260).finish(None);
    assert_eq!(permit.back(), Back::Leased(2));
}

#[test]
fn cancel_ends_a_wait_and_returns_only_what_back_took() {
    let capacity = pool(2);
    let (mut holder, _) = hold(&capacity, 2, 0);
    let mut seat = capacity.register().unwrap();
    let works = files(2, 1, 8);
    let remote = tier(1, Kind::Backlog, Allocation::Remote(None), &works);
    seat.turn(0).finish(Some(&remote));
    let permit = flight(&seat.handoff(), &remote, &works);
    assert_eq!(permit.back(), Back::Busy);
    permit.cancel();
    holder.turn(1).finish(None);
    let mut peer = capacity.register().unwrap();
    let mut turn = peer.turn(2);
    assert_eq!(
        turn.offer(ask(Kind::Backlog, 2, 2)).unwrap().workers,
        2,
        "no queue left"
    );
    turn.finish(None);
    assert_eq!(permit.back(), Back::Leased(2));
    permit.cancel(); // granted, not launched
    assert_eq!(capacity.usage(), usage(0, 0, 0));
    seat.turn(3).finish(Some(&remote));
    assert_eq!(capacity.usage(), usage(0, 0, 0));

    // A direct local leg's lease is the tier's, not the return's.
    let mut other = capacity.register().unwrap();
    let local = tier(3, Kind::Backlog, Allocation::Local(2), &works);
    let mut turn = other.turn(4);
    assert_eq!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().workers, 2);
    turn.finish(Some(&local));
    let direct = flight(&other.handoff(), &local, &works);
    assert_eq!(direct.back(), Back::Leased(2));
    direct.cancel();
    assert_eq!(capacity.usage(), usage(2, 0, 0));
}

#[test]
fn an_old_generation_is_never_revived() {
    let capacity = pool(2);
    let (mut holder, _) = hold(&capacity, 2, 0);
    let mut seat = capacity.register().unwrap();
    let works = files(2, 1, 8);
    let first = tier(1, Kind::Backlog, Allocation::Remote(None), &works);
    seat.turn(0).finish(Some(&first));
    let old = flight(&seat.handoff(), &first, &works);
    assert_eq!(old.back(), Back::Busy);
    seat.turn(1).finish(None); // exact ack of the first run
    assert_eq!(old.back(), Back::Retired, "late return after ack");
    let second = tier(2, Kind::Backlog, Allocation::Remote(None), &works);
    seat.turn(2).finish(Some(&second));
    let new = flight(&seat.handoff(), &second, &works);
    assert_eq!(
        old.back(),
        Back::Retired,
        "a replacement does not revive it"
    );
    old.away();
    old.cancel();
    holder.turn(3).finish(None);
    assert_eq!(new.back(), Back::Leased(2), "the old wait held no place");
    drop(old);
    assert_eq!(capacity.usage(), usage(2, 0, 0));
}

#[test]
fn away_and_back_before_the_turn_settles() {
    let capacity = pool(4);
    let mut seat = capacity.register().unwrap();
    let works = files(2, 1, 8);
    let backlog = tier(1, Kind::Backlog, Allocation::Local(2), &works);
    let handoff = seat.handoff();
    let mut turn = seat.turn(0);
    // Alternatives reserved 3; the tier launched at 2.
    assert_eq!(turn.offer(ask(Kind::Backlog, 3, 1)).unwrap().workers, 3);
    let permit = flight(&handoff, &backlog, &works);
    permit.away();
    assert_eq!(capacity.usage(), usage(0, 0, 0));
    turn.finish(Some(&backlog));
    assert_eq!(capacity.usage(), usage(0, 0, 0), "settle adopts the move");
    assert_eq!(permit.back(), Back::Leased(2));
    seat.turn(1).finish(Some(&backlog));
    assert_eq!(capacity.usage(), usage(2, 0, 0));

    let edit = tier(2, Kind::Edit, Allocation::Unleased, &works);
    let mut peer = capacity.register().unwrap();
    let handoff = peer.handoff();
    let turn = peer.turn(2);
    let permit = flight(&handoff, &edit, &works);
    permit.away();
    assert_eq!(permit.back(), Back::Unleased(2));
    turn.finish(Some(&edit));
    assert_eq!(capacity.usage(), usage(2, 0, 2));
}

#[test]
fn a_minimum_above_the_clone_limit_is_unsatisfiable_not_busy() {
    let capacity = pool(2);
    let mut seat = capacity.register().unwrap();
    let works = files(3, 3, 3);
    let remote = tier(1, Kind::Slow, Allocation::Remote(None), &works);
    seat.turn(0).finish(Some(&remote));
    let permit = flight(&seat.handoff(), &remote, &works);
    assert_eq!(permit.back(), Back::Unsatisfiable);
    let mut peer = capacity.register().unwrap();
    let mut turn = peer.turn(1);
    assert_eq!(
        turn.offer(ask(Kind::Backlog, 2, 2)).unwrap().workers,
        2,
        "held no place"
    );
    turn.finish(None);
    assert_eq!(capacity.usage(), usage(0, 0, 0));
}

#[test]
fn the_entitlement_keeps_the_original_kind_and_lease() {
    let works = files(2, 1, 8);
    for (kind, allocation, leased) in [
        (Kind::Slow, Allocation::Remote(None), true),
        (Kind::Batch, Allocation::Remote(Some(3)), true),
        (Kind::Batch, Allocation::Unleased, false),
        (Kind::Edit, Allocation::Unleased, false),
        (Kind::Backlog, Allocation::Local(2), true),
    ] {
        let t = tier(1, kind, allocation, &works);
        let e = Entitlement::of(&t, &works.iter().collect::<Vec<_>>());
        assert_eq!((e.kind(), e.leased()), (kind, leased));
    }
}

/// 032-551: a run that the planner counts as remote never starts here in its
/// own dispatch, whatever its kind. An edit's tier is never `Remote`.
#[test]
fn only_what_the_planner_counts_as_remote_queues_again() {
    let mut works = files(2, 1, 1);
    let away = Allocation::Remote(None);
    for kind in [Kind::Batch, Kind::Turn, Kind::Backlog, Kind::Slow] {
        for (allocation, queues) in [
            (away, true),
            (Allocation::Remote(Some(2)), true),
            (Allocation::Local(1), false),
            (Allocation::Unleased, false),
        ] {
            for (first, second) in [(false, false), (true, false), (true, true)] {
                (works[0].here, works[1].here) = (first, second);
                let e =
                    Entitlement::of(&tier(1, kind, allocation, &works), &[&works[0], &works[1]]);
                assert_eq!(e.queues(), queues, "{kind:?} {allocation:?}");
                // Planned here because it all came back: it is not sent again.
                assert_eq!(e.here(), !queues && first && second);
            }
        }
    }
}

#[test]
fn two_dispatches_of_one_registration_keep_separate_charges() {
    for first in [0, 1] {
        let capacity = pool(6);
        let mut seat = capacity.register().unwrap();
        let works = files(3, 1, 8);
        let handoff = seat.handoff();
        let tiers = [1, 2].map(|id| tier(id, Kind::Backlog, Allocation::Local(3), &works));
        let mut permits = vec![];
        for n in 0..2 {
            let mut turn = seat.turn(n as u64);
            assert_eq!(turn.offer(ask(Kind::Backlog, 3, 1)).unwrap().workers, 3);
            permits.push(flight(&handoff, &tiers[n], &works));
            turn.finish(&tiers[..=n]);
        }
        assert_eq!(capacity.usage(), usage(6, 0, 0));
        permits[first].away();
        assert_eq!(capacity.usage(), usage(3, 0, 0));
        assert_eq!(permits[1 - first].back(), Back::Leased(3));
        // The other one's ack ends neither this wait nor this charge.
        let _peer = hold(&capacity, 3, 2);
        assert_eq!(permits[first].back(), Back::Busy);
        seat.turn(3).interrupted([&tiers[first]]);
        assert_eq!(permits[1 - first].back(), Back::Retired);
        assert_eq!(permits[first].back(), Back::Leased(3));
        seat.turn(4).finish([&tiers[first]]);
        assert_eq!(capacity.usage(), usage(6, 0, 0));
        seat.turn(5).finish(None);
        assert_eq!(capacity.usage(), usage(3, 0, 0));
    }
}

/// 032-551: a denied planner keeps asking while one of its tiers runs.
#[test]
fn a_running_tier_does_not_answer_the_next_ask() {
    let capacity = pool(3);
    let mut seat = capacity.register().unwrap();
    let works = files(2, 1, 8);
    let running = tier(1, Kind::Backlog, Allocation::Local(2), &works);
    let mut turn = seat.turn(0);
    assert_eq!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().workers, 2);
    turn.finish([&running]);
    let mut turn = seat.turn(1);
    assert!(turn.offer(ask(Kind::Backlog, 2, 2)).is_none());
    assert_eq!(turn.finish([&running]).retry_at, Some(26));
    seat.turn(2).finish(None);
    assert_eq!(capacity.usage(), usage(0, 0, 0));
}
