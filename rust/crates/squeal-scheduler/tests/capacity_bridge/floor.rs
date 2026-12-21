//! 032-376, decision 19219 (026-33): with registered limits, a runner
//! floor above the permanent cap runs the whole tier at the cap. Temporary
//! pressure, a background budget or a fair share never lowers it. Group
//! multipliers and clone-only pools keep their own answers.
use super::*;
use squeal_scheduler::capacity::Back;
use squeal_scheduler::capacity::Entitlement;

/// Vitest-like files with a known floor of 2 and ceiling of 2.
fn floored(n: u32) -> Vec<Work> {
    (0..n)
        .map(|p| Work {
            min_workers: 2,
            max_workers: 2,
            ..work(p)
        })
        .collect()
}

fn backlog(n: u32) -> Scheduler {
    let mut s = Scheduler::new(Policy::new(4, 20, None));
    for w in floored(n) {
        s.enqueue(0, w, Origin::Backlog);
    }
    s
}

/// A pending first step, its demand, and the step after the agent staged `grant`.
fn admit(
    a: &mut Admission,
    ex: &mut Exchange,
    s: &mut Scheduler,
    grant: usize,
) -> (host::Ask, u64, Tier) {
    let mut turn = a.turn(0);
    assert!(matches!(s.step(0, |q| turn.offer(q)), Step::Idle(_)));
    assert_eq!(
        turn.finish(None).retry_at,
        Some(25),
        "pending is no refusal"
    );
    let (root, generation, _, asked) = demand(ex, 1);
    assert_eq!(ex.staged(2, root, generation, 7, grant), Reply::Installed);
    let mut turn = a.turn(25);
    let Step::Start(t) = s.step(25, |q| turn.offer(q)) else {
        panic!("the staged grant starts the tier")
    };
    let decision = turn.finish(Some(&t));
    assert!(decision.unsatisfiable.is_none());
    (asked, generation, t)
}

#[test]
fn a_floor_above_the_hosts_most_keeps_the_backlog_intact_at_the_cap() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    assert!(ex.limits(root, Limits { most: 1, budget: 1 }));
    let mut s = backlog(4);
    let (asked, generation, t) = admit(&mut a, &mut ex, &mut s, 1);
    assert_eq!((asked.want, asked.least), (2, 1), "raw want, agreed least");
    assert_eq!(asked.kind, host::Kind::Backlog);
    assert_eq!((t.files.len(), t.allocation), (4, Allocation::Local(1)));
    assert_eq!(ex.stats().generations, 1, "one demand, no singleton probe");
    assert_eq!(
        ex.poll(26),
        vec![Notice::Claimed {
            root,
            generation,
            token: 7
        }]
    );
    // Charged through cancellation; only the exact ack releases.
    a.turn(30).finish(Some(&t));
    assert_eq!(capacity.usage().local, 1);
    assert!(ex.poll(31).is_empty());
    a.turn(40).interrupted(None);
    assert_eq!(capacity.usage().local, 0);
    assert_eq!(ex.poll(41), vec![Notice::Release { root, token: 7 }]);
}

#[test]
fn a_leased_batch_runs_whole_at_the_cap_but_a_real_refusal_stays_edit_sized() {
    let batch = || {
        let mut s = Scheduler::new(Policy::new(2, 20, None));
        let ids: Vec<FileId> = floored(4)
            .into_iter()
            .map(|w| {
                let id = w.id;
                s.enqueue(0, w, Origin::Backlog);
                id
            })
            .collect();
        s.promote(0, &ids, 100_000);
        s
    };
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    assert!(ex.limits(a.root(), Limits { most: 1, budget: 1 }));
    let mut s = batch();
    let (asked, _, t) = admit(&mut a, &mut ex, &mut s, 1);
    assert_eq!(
        (asked.kind, asked.want, asked.least),
        (host::Kind::Checkpoint, 2, 1)
    );
    assert_eq!((t.kind, t.files.len()), (Kind::Batch, 4));
    assert_eq!(t.allocation, Allocation::Local(1));

    // A real refusal under the same cap keeps the edit-sized exception.
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    assert!(ex.limits(a.root(), Limits { most: 1, budget: 1 }));
    let mut s = batch();
    let mut turn = a.turn(0);
    assert!(matches!(s.step(0, |q| turn.offer(q)), Step::Idle(_)));
    turn.finish(None);
    let (root, generation, _, _) = demand(&mut ex, 1);
    ex.refused(2, root, generation, Answer::Busy);
    let mut turn = a.turn(25);
    let Step::Start(t) = s.step(25, |q| turn.offer(q)) else {
        panic!()
    };
    assert_eq!((t.files.len(), t.allocation), (2, Allocation::Unleased));
    turn.finish(Some(&t));
}

#[test]
fn temporary_pressure_and_a_small_budget_keep_the_full_floor() {
    // Background budget 1 under most 3: not a permanent cap.
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    assert!(ex.limits(a.root(), Limits { most: 3, budget: 1 }));
    let mut s = backlog(4);
    let mut turn = a.turn(0);
    assert!(matches!(s.step(0, |q| turn.offer(q)), Step::Idle(_)));
    turn.finish(None);
    let (root, generation, _, asked) = demand(&mut ex, 1);
    assert_eq!((asked.want, asked.least), (2, 2));
    assert_eq!(ex.staged(2, root, generation, 9, 1), Reply::Stale);
    // A fair-share refusal is a wait, never a narrower floor.
    ex.refused(3, root, generation, Answer::Busy);
    let mut turn = a.turn(25);
    assert!(matches!(s.step(25, |q| turn.offer(q)), Step::Idle(_)));
    turn.finish(None);

    // Most 2 with one clone slot held elsewhere: wait for both.
    let (capacity, mut ex) = hosted(2);
    let mut peer = capacity.register().unwrap();
    let mut a = capacity.register().unwrap();
    assert!(ex.limits(a.root(), Limits { most: 2, budget: 2 }));
    let held = tier(Kind::Edit, Allocation::Unleased, 1);
    peer.turn(0).finish(Some(&held));
    let mut s = backlog(4);
    for now in [0, 25, 50] {
        let mut turn = a.turn(now);
        assert!(matches!(s.step(now, |q| turn.offer(q)), Step::Idle(_)));
        assert!(turn.finish(None).retry_at.is_some());
    }
    assert!(
        ex.poll(51)
            .iter()
            .all(|n| !matches!(n, Notice::Demand { .. })),
        "no stage while the clone lacks room for the floor"
    );
    peer.turn(60).interrupted(None);
    let mut turn = a.turn(75);
    assert!(matches!(s.step(75, |q| turn.offer(q)), Step::Idle(_)));
    turn.finish(None);
    let (root, generation, _, asked) = demand(&mut ex, 76);
    assert_eq!((asked.want, asked.least), (2, 2));
    assert_eq!(ex.staged(77, root, generation, 3, 2), Reply::Installed);
    let mut turn = a.turn(100);
    let Step::Start(t) = s.step(100, |q| turn.offer(q)) else {
        panic!()
    };
    assert_eq!((t.files.len(), t.allocation), (4, Allocation::Local(2)));
    turn.finish(Some(&t));
}

#[test]
fn a_group_multiplier_above_the_cap_is_never_clamped() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    assert!(ex.limits(a.root(), Limits { most: 1, budget: 1 }));
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let mut policy = Group::slow(Moment::Pause, 3);
    policy.workers_per_file = 2;
    s.configure_group(0, policy);
    let mut w = work(0);
    w.group = Some(0);
    s.enqueue(0, w, Origin::Backlog);
    s.set_idle(true);
    let mut turn = a.turn(0);
    let mut asks = vec![];
    assert!(matches!(
        s.step(0, |q| {
            asks.push((q.kind, q.least));
            turn.offer(q)
        }),
        Step::Idle(_)
    ));
    assert_eq!(asks, [(Kind::Slow, 2)]);
    assert_eq!(turn.finish(None).unsatisfiable.unwrap().least, 2);
    assert!(
        ex.poll(1)
            .iter()
            .all(|n| !matches!(n, Notice::Demand { .. }))
    );
}

#[test]
fn a_return_takes_the_cap_through_repeated_trips_and_exact_ack() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    assert!(ex.limits(root, Limits { most: 1, budget: 1 }));
    let w = floored(4);
    let remote = tier(Kind::Backlog, Allocation::Remote(None), 4);
    a.turn(0).finish(Some(&remote));
    let permit = a
        .handoff()
        .flight(Entitlement::of(&remote, &w.iter().collect::<Vec<_>>()));
    assert_eq!(permit.back(), Back::Busy, "no answer yet is a wait");
    let (_, generation, _, asked) = demand(&mut ex, 1);
    assert_eq!((asked.want, asked.least), (2, 1), "raw want, agreed least");
    assert_eq!(ex.staged(2, root, generation, 11, 1), Reply::Installed);
    assert_eq!(permit.back(), Back::Leased(1));
    assert_eq!(capacity.usage().local, 1);
    // Away and back again asks no more than it gave back.
    permit.away();
    assert_eq!(capacity.usage().local, 0);
    assert!(ex.poll(3).contains(&Notice::Release { root, token: 11 }));
    assert_eq!(permit.back(), Back::Busy);
    let (_, again, _, asked) = demand(&mut ex, 4);
    assert_eq!((asked.want, asked.least), (1, 1));
    assert_eq!(ex.staged(5, root, again, 12, 1), Reply::Installed);
    assert_eq!(permit.back(), Back::Leased(1));
    // Cancel before the local run returns what back took.
    permit.cancel();
    assert_eq!(capacity.usage().local, 0);
    assert!(ex.poll(6).contains(&Notice::Release { root, token: 12 }));
    // A third trip, then the exact ack ends the charge.
    assert_eq!(permit.back(), Back::Busy);
    let (_, third, _, _) = demand(&mut ex, 7);
    assert_eq!(ex.staged(8, root, third, 13, 1), Reply::Installed);
    assert_eq!(permit.back(), Back::Leased(1));
    a.turn(9).finish(Some(&remote));
    assert_eq!(capacity.usage().local, 1, "a running return stays charged");
    a.turn(10).interrupted(None);
    assert_eq!(capacity.usage().local, 0);
    assert!(ex.poll(11).contains(&Notice::Release { root, token: 13 }));
}

/// The agent's half with the real 359 policy: the pool's own clamp
/// (`fewest = min(want, most, least)`) stages what the owner agreed.
#[test]
fn the_real_host_policy_stages_the_agreed_minimum() {
    let config = |slots, project: Option<usize>| host::Config {
        id: "me".into(),
        host_slots: slots,
        cpus: 8,
        background_share: 0.75,
        project: project.map(|slots| host::Project {
            id: "p".into(),
            slots,
        }),
        log: false,
    };
    for c in [config(1, None), config(8, Some(1))] {
        const T: i64 = 1_800_000_000_000;
        let mut pool = host::Pool::new(c, None, None, T);
        let (capacity, mut ex) = hosted(4);
        let mut a = capacity.register().unwrap();
        let most = pool.most();
        assert_eq!(most, 1);
        assert!(ex.limits(a.root(), Limits { most, budget: 1 }));
        let mut s = backlog(4);
        let mut turn = a.turn(0);
        assert!(matches!(s.step(0, |q| turn.offer(q)), Step::Idle(_)));
        turn.finish(None);
        let (root, generation, _, asked) = demand(&mut ex, 1);
        let plan = pool.look(asked, &[], T).unwrap();
        assert_eq!(plan.fewest, asked.least);
        let kept = plan.keep(plan.seek + plan.reserve);
        let settled = pool.settle(plan, kept, |_| Ok::<(), ()>(())).unwrap();
        assert_eq!(settled.grant, 1);
        assert_eq!(
            ex.staged(2, root, generation, 5, settled.grant),
            Reply::Installed
        );
        let mut turn = a.turn(25);
        let Step::Start(t) = s.step(25, |q| turn.offer(q)) else {
            panic!()
        };
        assert_eq!((t.files.len(), t.allocation), (4, Allocation::Local(1)));
        turn.finish(Some(&t));
    }
}
