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
