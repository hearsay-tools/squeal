//! 032-353: an equal-priority waiter keeps its place across a step that
//! returned before planning (a timer-only reconcile, a pending write) and the
//! observation after a commit. Only its own offers renew that place; a
//! planned turn without an ask, expiry, a dropped turn or retirement end it.
use super::*;

const BACKLOG: Ask = Ask {
    lane: Lane(0),
    kind: Kind::Backlog,
    want: 200,
    least: 1,
    pool: PoolAsk::of(Kind::Backlog),
};

/// A launches a backlog tier that fills the pool of three.
fn hold(capacity: &Capacity, a: &mut capacity::Admission, now: u64) -> Tier {
    let mut planner = Scheduler::new(Policy::new(4, 200, None));
    for path in 0..10 {
        planner.enqueue(now, work(path), Origin::Backlog);
    }
    let mut turn = a.turn(now);
    let Step::Start(tier) = planner.step(now, |q| turn.offer(q)) else {
        panic!("an empty pool admits A");
    };
    assert_eq!(tier.allocation, Allocation::Local(3));
    assert_eq!(turn.finish(Some(&tier)).retry_at, None);
    assert_eq!(capacity.usage().local, 3);
    tier
}

/// The engine stepped but returned before its planner: no offer at all.
fn no_ask(admission: &mut capacity::Admission, now: u64) {
    let decision = admission.turn(now).interrupted(None);
    assert_eq!(
        decision.retry_at, None,
        "a no-ask turn adds no capacity wake"
    );
}

fn granted(admission: &mut capacity::Admission, now: u64) -> usize {
    let mut turn = admission.turn(now);
    let workers = turn.offer(BACKLOG).expect("granted").workers;
    turn.finish(None);
    workers
}

#[test]
fn head_waiter_keeps_its_place_when_it_reoffers_before_the_release() {
    let capacity = pool(3);
    let (mut a, mut b, mut c) = (
        capacity.register().unwrap(),
        capacity.register().unwrap(),
        capacity.register().unwrap(),
    );
    let tier = hold(&capacity, &mut a, 0);
    denied(&mut b, 1, BACKLOG);
    denied(&mut c, 2, BACKLOG);
    for now in [10, 12, 15] {
        no_ask(&mut b, now); // repeated timer-only turns
    }
    denied(&mut b, 26, BACKLOG);
    denied(&mut c, 27, BACKLOG);
    // Cancellation and terminal events keep A's charge until its ack.
    a.turn(30).finish(Some(&tier));
    assert_eq!(capacity.usage().local, 3);
    a.turn(40).finish(None);
    assert_eq!(capacity.usage().local, 0);
    denied(&mut a, 40, BACKLOG); // A asks again at once, behind B and C
    denied(&mut c, 41, BACKLOG);
    assert_eq!(granted(&mut b, 51), 3);
    b.turn(60).finish(None); // B ran nothing: release
    denied(&mut a, 61, BACKLOG);
    assert_eq!(granted(&mut c, 62), 3);
}

#[test]
fn head_waiter_keeps_its_place_when_the_release_lands_before_it_reoffers() {
    let capacity = pool(3);
    let (mut a, mut b, mut c) = (
        capacity.register().unwrap(),
        capacity.register().unwrap(),
        capacity.register().unwrap(),
    );
    let tier = hold(&capacity, &mut a, 0);
    denied(&mut b, 1, BACKLOG);
    denied(&mut c, 2, BACKLOG);
    no_ask(&mut b, 10);
    a.turn(15).finish(Some(&tier));
    a.turn(20).finish(None); // result ack
    denied(&mut a, 20, BACKLOG);
    denied(&mut c, 27, BACKLOG);
    no_ask(&mut b, 28);
    assert_eq!(granted(&mut b, 30), 3);
    assert_eq!(capacity.usage().reserved, 0);
}

#[test]
fn a_planned_turn_without_demand_gives_the_place_up_at_once() {
    let capacity = pool(3);
    let (mut a, mut b, mut c) = (
        capacity.register().unwrap(),
        capacity.register().unwrap(),
        capacity.register().unwrap(),
    );
    let tier = hold(&capacity, &mut a, 0);
    denied(&mut b, 1, BACKLOG);
    denied(&mut c, 2, BACKLOG);
    no_ask(&mut b, 10);
    // B's planner ran and found nothing more to ask for.
    assert_eq!(b.turn(15).finish(None).retry_at, None);
    a.turn(16).finish(Some(&tier));
    a.turn(20).finish(None);
    denied(&mut a, 20, BACKLOG);
    assert_eq!(granted(&mut c, 21), 3);
}

#[test]
fn an_interrupted_waiter_is_not_renewed_and_expires_on_time() {
    let capacity = pool(3);
    let (mut a, mut b, mut c) = (
        capacity.register().unwrap(),
        capacity.register().unwrap(),
        capacity.register().unwrap(),
    );
    let tier = hold(&capacity, &mut a, 0);
    denied(&mut b, 1, BACKLOG); // B's interest runs to 251
    denied(&mut c, 2, BACKLOG);
    a.turn(5).finish(Some(&tier));
    a.turn(20).finish(None);
    denied(&mut a, 20, BACKLOG); // behind B and C, interest to 270
    // Only interrupted steps reach B. None of them renews its place.
    let mut now = 10;
    while now < 260 {
        no_ask(&mut b, now);
        if now > 20 && now < 251 {
            denied(&mut c, now + 2, BACKLOG);
        }
        now += 25;
    }
    let mut turn = c.turn(252);
    assert_eq!(turn.offer(BACKLOG).unwrap().workers, 3, "B lapsed at 251");
    // B's later interrupted turns did not re-add it: it rejoins behind A.
    denied(&mut b, 253, BACKLOG);
    turn.finish(None);
    assert_eq!(granted(&mut a, 254), 3);
    a.turn(255).finish(None);
    assert_eq!(granted(&mut b, 256), 3);
}

/// Review challenge: only an offer renews. A no-ask turn at 240 leaves B's
/// interest ending at 251; a genuine offer at 249 moves it to 499.
#[test]
fn only_a_genuine_offer_renews_the_head_waiter() {
    for renewed in [false, true] {
        let capacity = pool(3);
        let (mut a, mut b, mut c) = (
            capacity.register().unwrap(),
            capacity.register().unwrap(),
            capacity.register().unwrap(),
        );
        let tier = hold(&capacity, &mut a, 0);
        denied(&mut b, 1, BACKLOG);
        denied(&mut c, 2, BACKLOG);
        no_ask(&mut b, 240);
        if renewed {
            denied(&mut b, 249, BACKLOG);
        }
        a.turn(249).finish(Some(&tier));
        a.turn(250).finish(None);
        let mut turn = c.turn(251);
        assert_eq!(turn.offer(BACKLOG).is_some(), !renewed);
        turn.finish(None);
        if renewed {
            assert_eq!(granted(&mut b, 252), 3);
        }
    }
}

#[test]
fn a_dropped_or_reclassed_waiter_does_not_keep_the_place() {
    let capacity = pool(3);
    let (mut a, mut b, mut c, mut d) = (
        capacity.register().unwrap(),
        capacity.register().unwrap(),
        capacity.register().unwrap(),
        capacity.register().unwrap(),
    );
    let tier = hold(&capacity, &mut a, 0);
    no_ask(&mut d, 0); // not waiting: an interrupted turn adds no place
    let batch = Ask {
        kind: Kind::Batch,
        ..BACKLOG
    };
    denied(&mut b, 1, batch);
    denied(&mut c, 2, BACKLOG);
    no_ask(&mut b, 10);
    // A priority change rejoins at the tail of the new class.
    denied(&mut b, 26, BACKLOG);
    denied(&mut d, 27, BACKLOG);
    a.turn(30).finish(Some(&tier));
    a.turn(31).finish(None);
    let mut turn = c.turn(32);
    assert_eq!(turn.offer(BACKLOG).unwrap().workers, 3);
    turn.finish(None);
    // A turn dropped unfinished (an unwinding step) clears B's place.
    no_ask(&mut b, 33);
    drop(b.turn(34));
    let mut turn = d.turn(35);
    assert_eq!(turn.offer(BACKLOG).unwrap().workers, 3);
    denied(&mut b, 36, BACKLOG);
    denied(&mut c, 37, BACKLOG); // behind B
    turn.finish(None);
    no_ask(&mut b, 38);
    drop(b); // retirement takes the place with it
    assert_eq!(granted(&mut c, 39), 3);
    assert_eq!(capacity.usage(), Default::default());
}
