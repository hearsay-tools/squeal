//! Interest, unclaimed stage, claim and lease lifetimes (H1, shutdown/ack).
use super::*;

#[test]
fn a_claimed_stage_outlives_a_stalled_owner_until_the_exact_ack() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    let generation = staged(&mut a, &mut ex, 0, 3, 3, 7);
    let mut turn = a.turn(25);
    assert_eq!(turn.offer(ask(Kind::Backlog, 3, 1)).unwrap().workers, 3);
    // The owner stalls inside its step: no finish for ten seconds.
    let late = ex.poll(10_000);
    assert_eq!(
        late,
        vec![Notice::Claimed {
            root,
            generation,
            token: 7
        }]
    );
    assert_eq!(ex.poll(20_000), vec![]);
    let running = tier(Kind::Backlog, Allocation::Local(2), 3);
    turn.finish(Some(&running));
    assert_eq!(
        ex.poll(20_001),
        vec![Notice::Shrink {
            root,
            token: 7,
            workers: 2
        }]
    );
    // Cancel, report and a failed ack keep the charge: observations with
    // the tier still active release nothing.
    a.turn(20_002).interrupted(Some(&running));
    a.turn(20_003).finish(Some(&running));
    assert_eq!(ex.poll(20_004), vec![]);
    assert_eq!(capacity.usage().local, 2);
    // The exact ack: the next observation has no active tier.
    a.turn(20_005).interrupted(None);
    assert_eq!(ex.poll(20_006), vec![Notice::Release { root, token: 7 }]);
    assert_eq!(capacity.usage().local, 0);
}

#[test]
fn an_unclaimed_stage_expires_with_its_interest_and_late_replies_are_stale() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    let generation = staged(&mut a, &mut ex, 0, 2, 2, 5);
    // No offer renews it: 250 ms on the clone clock later it is released,
    // not withdrawn (the driver's lease holds the look).
    assert_eq!(ex.poll(249), vec![]);
    assert_eq!(ex.poll(250), vec![Notice::Release { root, token: 5 }]);
    assert_eq!(ex.staged(251, root, generation, 6, 2), Reply::Stale);
    assert_eq!(
        ex.refused(251, root, generation, Answer::Busy),
        Reply::Stale
    );
    // A fresh offer is a new generation, never the expired one revived.
    let mut turn = a.turn(2_000);
    assert!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait);
    turn.finish(None);
    let (_, next, _, _) = demand(&mut ex, 2_001);
    assert!(next > generation);
}

#[test]
fn a_reply_after_slow_io_checks_the_agents_own_clock() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait);
    turn.finish(None);
    let (root, generation, _, _) = demand(&mut ex, 0);
    // The owner has not stepped since 0, but the agent's look took 400 ms.
    assert_eq!(ex.staged(400, root, generation, 9, 2), Reply::Stale);
    assert_eq!(ex.poll(401), vec![Notice::Withdrawn { root, generation }]);
}

#[test]
fn a_changed_demand_withdraws_the_old_generation_before_the_new_one() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 3, 1)).unwrap().wait);
    turn.finish(None);
    let (_, old, _, _) = demand(&mut ex, 1);
    let mut turn = a.turn(25);
    assert!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait);
    turn.finish(None);
    let notices = ex.poll(26);
    let Notice::Demand {
        generation: new,
        ask,
        ..
    } = notices[1]
    else {
        panic!("{notices:?}")
    };
    assert_eq!(
        notices[0],
        Notice::Withdrawn {
            root,
            generation: old
        }
    );
    assert_eq!(ask.want, 2);
    assert!(new > old);
    // A late answer for the old generation is stale: withdraw it.
    assert_eq!(ex.refused(27, root, old, Answer::Busy), Reply::Stale);
    assert_eq!(ex.staged(27, root, old, 3, 3), Reply::Stale);
    // Retirement: the live demand is withdrawn, the root retired, and a
    // reply after it is stale.
    drop(a);
    assert_eq!(
        ex.poll(28),
        vec![
            Notice::Withdrawn {
                root,
                generation: new
            },
            Notice::Retired { root }
        ]
    );
    assert_eq!(ex.staged(29, root, new, 4, 2), Reply::Stale);
    let b = capacity.register().unwrap();
    assert_ne!(b.root(), root);
}

#[test]
fn a_planned_turn_without_an_ask_withdraws_and_a_drop_mid_turn_releases() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait);
    turn.finish(None);
    let (_, generation, _, _) = demand(&mut ex, 1);
    // A timer-only reconcile keeps the demand; a planned empty turn ends it.
    a.turn(10).interrupted(None);
    assert_eq!(ex.poll(11), vec![]);
    a.turn(20).finish(None);
    assert_eq!(ex.poll(21), vec![Notice::Withdrawn { root, generation }]);
    // An owner that unwinds after its claim gives the provisional width back.
    let generation = staged(&mut a, &mut ex, 30, 2, 2, 11);
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut turn = a.turn(55);
        assert_eq!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().workers, 2);
        panic!("interrupted launch");
    }));
    assert!(unwound.is_err());
    assert_eq!(ex.poll(56), vec![Notice::Release { root, token: 11 },]);
    let _ = generation;
    assert_eq!(capacity.usage(), Default::default());
}

#[test]
fn repeated_registrations_with_a_stalled_agent_stay_bounded() {
    let (capacity, mut ex) = hosted(2);
    for i in 0..10_000u64 {
        let mut a = capacity.register().unwrap();
        let mut turn = a.turn(i);
        assert!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait);
        turn.finish(None);
        a.expect_backlog(3);
    }
    assert_eq!(
        ex.tracked(),
        0,
        "roots the agent never heard of leave nothing"
    );
    let mut a = capacity.register().unwrap();
    let generation = staged(&mut a, &mut ex, 20_000, 2, 2, 1);
    let root = a.root();
    drop(a);
    assert!(ex.tracked() > 0);
    assert_eq!(
        ex.poll(20_010),
        vec![Notice::Release { root, token: 1 }, Notice::Retired { root }]
    );
    assert_eq!(ex.tracked(), 0);
    assert_eq!(ex.staged(20_011, root, generation, 2, 2), Reply::Stale);
}
