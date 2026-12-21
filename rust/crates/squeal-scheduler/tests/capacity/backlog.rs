use super::*;

fn wide_backlog() -> Scheduler {
    let mut planner = Scheduler::new(Policy::new(4, 20, None));
    for i in 0..10 {
        planner.enqueue(
            0,
            Work {
                min_workers: 2,
                max_workers: 3,
                ..work(i)
            },
            Origin::Backlog,
        );
    }
    planner
}

#[test]
fn impossible_backlog_floor_leases_one_file() {
    let capacity = pool(1);
    let mut a = capacity.register().unwrap();
    let mut turn = a.turn(0);
    let Step::Start(tier) = wide_backlog().step(0, |q| turn.offer(q)) else {
        panic!("a single file fits");
    };
    assert_eq!(tier.files.len(), 1);
    assert_eq!(tier.allocation, Allocation::Local(1));
    assert!(turn.finish(Some(&tier)).unsatisfiable.is_none());
    assert_eq!(capacity.usage().local, 1);
}

#[test]
fn temporary_shortage_waits_for_the_wide_backlog() {
    let capacity = pool(3);
    let mut a = capacity.register().unwrap();
    let mut b = capacity.register().unwrap();
    let mut peer = b.turn(0);
    peer.offer(ask(Kind::Backlog, 2, 1)).unwrap();
    let mut planner = wide_backlog();
    let mut turn = a.turn(0);
    assert!(matches!(planner.step(0, |q| turn.offer(q)), Step::Idle(_)));
    let retry = turn.finish(None).retry_at.unwrap();
    peer.finish(None);
    let mut turn = a.turn(retry);
    let Step::Start(tier) = planner.step(retry, |q| turn.offer(q)) else {
        panic!()
    };
    assert_eq!(tier.files.len(), 10);
    assert_eq!(tier.allocation, Allocation::Local(3));
    turn.finish(Some(&tier));
}

#[test]
fn a_short_offer_only_splits_below_a_known_permanent_floor() {
    // The whole tier asks (least 2, want 3). Only below a permanent cap does
    // the head alone ask again, once, at its singleton width (1, 1).
    for (limit, expected) in [
        (None, vec![(2, 3)]),
        (Some(1), vec![(2, 3), (1, 1)]),
        (Some(3), vec![(2, 3)]),
    ] {
        let mut asks = Vec::new();
        let step = wide_backlog().step(0, |q| {
            asks.push((q.least, q.want));
            Some(Grant {
                workers: 1,
                full_width: limit,
                most: limit,
                least: None,
                wait: false,
            })
        });
        assert_eq!(asks, expected, "limit {limit:?}");
        if limit == Some(1) {
            let Step::Start(tier) = step else { panic!() };
            assert_eq!(tier.files.len(), 1);
            assert_eq!(tier.allocation, Allocation::Local(1));
        } else {
            assert!(matches!(step, Step::Idle(_)));
        }
    }
}

#[test]
fn an_agreed_minimum_at_the_cap_keeps_the_whole_tier() {
    // A hosted grant with registered limits states its agreed minimum
    // (decision 19219): the raw least 2 above most 1 no longer splits.
    let mut asks = Vec::new();
    let step = wide_backlog().step(0, |q| {
        asks.push((q.least, q.want));
        Some(Grant {
            workers: 1,
            full_width: Some(1),
            most: Some(1),
            least: Some(1),
            wait: false,
        })
    });
    assert_eq!(asks, [(2, 3)]);
    let Step::Start(tier) = step else { panic!() };
    assert_eq!(
        (tier.files.len(), tier.allocation),
        (10, Allocation::Local(1))
    );
}
