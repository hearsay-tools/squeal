//! Planner offers through the bridge: pending vs refusal, policy, H2 order,
//! alternatives, the permanent cap and cadence.
use super::*;

fn batch(files: u32) -> Scheduler {
    let mut s = Scheduler::new(Policy::new(2, 20, None));
    let ids: Vec<FileId> = (0..files)
        .map(|p| {
            s.enqueue(0, work(p), Origin::Backlog);
            work(p).id
        })
        .collect();
    s.promote(0, &ids, 100_000);
    s
}

#[test]
fn a_named_batch_waits_for_the_first_answer_then_takes_a_checkpoint_lease() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let mut s = batch(4);
    let mut turn = a.turn(0);
    assert!(
        matches!(s.step(0, |q| turn.offer(q)), Step::Idle(_)),
        "no Unleased before an answer"
    );
    assert_eq!(turn.finish(None).retry_at, Some(25));
    let (root, generation, purpose, asked) = demand(&mut ex, 1);
    assert_eq!(purpose, Purpose::Planner);
    assert_eq!(
        (asked.kind, asked.lane),
        (host::Kind::Checkpoint, host::Lane::Fast)
    );
    assert_eq!((asked.want, asked.least), (4, 1));
    assert_eq!(ex.staged(2, root, generation, 70, 4), Reply::Installed);
    let mut turn = a.turn(25);
    let Step::Start(t) = s.step(25, |q| turn.offer(q)) else {
        panic!()
    };
    assert_eq!((t.kind, t.allocation), (Kind::Batch, Allocation::Local(4)));
    assert_eq!(t.pool.kind, host::Kind::Checkpoint);
    turn.finish(Some(&t));
    assert_eq!(
        ex.poll(26),
        vec![Notice::Claimed {
            root,
            generation,
            token: 70
        }]
    );
}

#[test]
fn a_real_refusal_keeps_the_batchs_edit_sized_unleased_exception() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let mut s = batch(4);
    let mut turn = a.turn(0);
    assert!(matches!(s.step(0, |q| turn.offer(q)), Step::Idle(_)));
    turn.finish(None);
    let (root, generation, _, _) = demand(&mut ex, 1);
    assert_eq!(
        ex.refused(2, root, generation, Answer::Busy),
        Reply::Installed
    );
    let mut turn = a.turn(25);
    let Step::Start(t) = s.step(25, |q| turn.offer(q)) else {
        panic!()
    };
    assert_eq!((t.allocation, t.files.len()), (Allocation::Unleased, 2));
    assert!(!turn.finish(Some(&t)).host_failed);
    assert_eq!(
        ex.poll(26),
        vec![
            Notice::Withdrawn { root, generation },
            Notice::Running { root, workers: 2 }
        ]
    );
}

#[test]
fn polling_every_25_ms_makes_one_demand_and_one_wake() {
    let (capacity, mut ex) = hosted(2);
    let mut a = capacity.register().unwrap();
    let mut now = 0;
    let mut answered = None;
    while now <= 2_000 {
        let mut turn = a.turn(now);
        assert!(
            turn.offer(ask(Kind::Backlog, 2, 1))
                .is_none_or(|g| g.workers == 0)
        );
        assert_eq!(turn.finish(None).retry_at, Some(now + 25));
        if now == 100 {
            let (root, generation, _, _) = demand(&mut ex, now);
            assert_eq!(
                ex.refused(now, root, generation, Answer::Busy),
                Reply::Installed
            );
            answered = Some(generation);
        }
        now += 25;
    }
    assert!(answered.is_some());
    let stats = ex.stats();
    assert_eq!((stats.generations, stats.wakes), (1, 1), "{stats:?}");
    assert_eq!(ex.poll(now), vec![], "renewals are not work for the agent");
}

#[test]
fn a_refused_backlog_head_lets_a_runnable_checkpoint_pass_without_losing_its_place() {
    let (capacity, mut ex) = hosted(2);
    let (mut a, mut b) = (capacity.register().unwrap(), capacity.register().unwrap());
    let slow = ask(Kind::Slow, 1, 1);
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 2, 2)).unwrap().wait);
    turn.finish(None);
    // A junior stages nothing while the senior head is unanswered.
    let mut turn = b.turn(1);
    assert!(turn.offer(slow).is_none());
    turn.finish(None);
    let (ra, ga, _, _) = demand(&mut ex, 2);
    assert_eq!(ra, a.root());
    assert_eq!(ex.refused(3, ra, ga, Answer::Busy), Reply::Installed);
    // Refused, A keeps its place by offering but no longer heads the queue.
    let mut turn = a.turn(25);
    assert!(turn.offer(ask(Kind::Backlog, 2, 2)).is_none());
    turn.finish(None);
    let mut turn = b.turn(26);
    assert!(turn.offer(slow).unwrap().wait);
    turn.finish(None);
    let (rb, gb, _, asked) = demand(&mut ex, 27);
    assert_eq!((rb, asked.kind), (b.root(), host::Kind::Checkpoint));
    assert_eq!(ex.staged(28, rb, gb, 1, 1), Reply::Installed);
    let mut turn = b.turn(50);
    assert_eq!(turn.offer(slow).unwrap().workers, 1);
    turn.finish(Some(&tier(Kind::Slow, Allocation::Local(1), 1)));
    // The agent's recheck stages A: A is the head again, ahead of a new
    // Backlog junior from B, and claims.
    let mut turn = a.turn(60);
    assert!(turn.offer(ask(Kind::Backlog, 2, 2)).is_none());
    turn.finish(None);
    ex.poll(61);
    assert_eq!(ex.staged(62, ra, ga, 2, 2), Reply::Installed);
    let mut turn = a.turn(75);
    assert!(
        turn.offer(ask(Kind::Backlog, 2, 2)).is_none(),
        "B holds a clone slot"
    );
    turn.finish(None);
    b.turn(80).interrupted(None);
    let mut turn = a.turn(100);
    assert_eq!(turn.offer(ask(Kind::Backlog, 2, 2)).unwrap().workers, 2);
}

#[test]
fn alternatives_in_one_turn_reuse_one_claim_only_under_the_same_policy() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    staged(&mut a, &mut ex, 0, 3, 3, 4);
    let mut turn = a.turn(25);
    assert_eq!(turn.offer(ask(Kind::Backlog, 3, 1)).unwrap().workers, 3);
    assert_eq!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().workers, 2);
    // A checkpoint alternative cannot use backlog permission (H3).
    assert!(turn.offer(ask(Kind::Batch, 2, 1)).unwrap().wait);
    assert_eq!(capacity.usage().reserved, 3, "the maximum, never the sum");
    turn.finish(Some(&tier(Kind::Backlog, Allocation::Local(2), 2)));
    let notices = ex.poll(26);
    assert!(
        notices.contains(&Notice::Shrink {
            root,
            token: 4,
            workers: 2
        }),
        "{notices:?}"
    );
}

#[test]
fn without_limits_a_clone_cap_runs_the_head_alone_while_a_temporary_one_waits() {
    let floor2 = || {
        let mut s = Scheduler::new(Policy::new(4, 20, None));
        for p in 0..2 {
            let w = Work {
                min_workers: 2,
                max_workers: 3,
                ..work(p)
            };
            s.enqueue(0, w, Origin::Backlog);
        }
        s
    };
    // Permanent before limits are registered: the clone limit is 1.
    // Retries keep one singleton demand. With registered limits the tier
    // stays whole at the cap instead (`floor.rs`, decision 19219).
    let (capacity, mut ex) = hosted(1);
    let mut a = capacity.register().unwrap();
    let mut s = floor2();
    for now in [0, 25, 50] {
        let mut turn = a.turn(now);
        assert!(matches!(s.step(now, |q| turn.offer(q)), Step::Idle(_)));
        assert!(turn.finish(None).unsatisfiable.is_none());
    }
    let (root, generation, _, asked) = demand(&mut ex, 51);
    assert_eq!((asked.want, asked.least), (1, 1));
    assert_eq!(
        ex.stats().generations,
        1,
        "the wide probe never replaces the singleton"
    );
    assert_eq!(ex.staged(52, root, generation, 1, 1), Reply::Installed);
    let mut turn = a.turn(75);
    let Step::Start(t) = s.step(75, |q| turn.offer(q)) else {
        panic!()
    };
    assert_eq!((t.files.len(), t.allocation), (1, Allocation::Local(1)));
    turn.finish(Some(&t));
    // Temporary: most 3, the host refuses the floor of 2. Both files wait.
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    ex.limits(a.root(), Limits { most: 3, budget: 3 });
    let mut s = floor2();
    let mut turn = a.turn(0);
    assert!(matches!(s.step(0, |q| turn.offer(q)), Step::Idle(_)));
    turn.finish(None);
    let (root, generation, _, asked) = demand(&mut ex, 1);
    assert_eq!((asked.want, asked.least), (2, 2));
    assert_eq!(
        ex.staged(2, root, generation, 9, 1),
        Reply::Stale,
        "below the minimum"
    );
    ex.refused(3, root, generation, Answer::Busy);
    let mut turn = a.turn(25);
    assert!(matches!(s.step(25, |q| turn.offer(q)), Step::Idle(_)));
}

#[test]
fn an_explicit_pool_failure_runs_on_clone_accounting_and_says_so() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().wait);
    turn.finish(None);
    let (root, generation, _, _) = demand(&mut ex, 1);
    assert!(!a.handoff().host_failed(), "no answer is not a failure");
    assert_eq!(
        ex.refused(2, root, generation, Answer::Failed),
        Reply::Installed
    );
    let mut turn = a.turn(25);
    assert_eq!(turn.offer(ask(Kind::Backlog, 2, 1)).unwrap().workers, 2);
    assert!(
        turn.finish(Some(&tier(Kind::Backlog, Allocation::Local(2), 2)))
            .host_failed
    );
    assert!(a.handoff().host_failed());
    assert_eq!(ex.stats().failures, 1);
}

/// `run --all`: a requested slow file asks the pool for nothing, so it must
/// not start first while the fast file's first answer is on its way.
#[test]
fn an_ask_without_an_answer_yet_holds_the_slow_files_behind_it() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let mut s = Scheduler::new(Policy::new(2, 20, None));
    s.configure_group(1, Group::slow(Moment::Manual, 1));
    let slow = Work {
        group: Some(1),
        ..work(2)
    };
    s.enqueue(0, work(1), Origin::Backlog);
    s.enqueue(0, slow, Origin::Backlog);
    assert!(s.request(work(1).id, "key-1") && s.request(work(2).id, "key-2"));
    let mut turn = a.turn(0);
    assert!(matches!(s.step(0, |q| turn.offer(q)), Step::Idle(_)));
    turn.finish(None);
    let (root, generation, _, _) = demand(&mut ex, 1);
    assert_eq!(ex.staged(2, root, generation, 70, 1), Reply::Installed);
    let mut turn = a.turn(25);
    let Step::Start(t) = s.step(25, |q| turn.offer(q)) else {
        panic!()
    };
    assert_eq!(t.files, [work(1).id]);
    turn.finish(Some(&t));
}

/// Two runners' lanes share the one ask of a clone. After a refusal of the
/// first, the second is unanswered for as long as the pool is busy, and that
/// must not hold a requested slow file, which needs no slot.
#[test]
fn a_refused_lane_does_not_hold_the_requested_slow_file() {
    let (capacity, mut ex) = hosted(4);
    let mut a = capacity.register().unwrap();
    let mut s = Scheduler::new(Policy::new(2, 20, None));
    s.configure_group(1, Group::slow(Moment::Manual, 1));
    let slow = Work {
        group: Some(1),
        ..work(3)
    };
    s.enqueue(0, work(1), Origin::Backlog);
    for id in [2, 4] {
        let mut other = work(id);
        (other.lane, other.part) = (Lane(2), 2);
        s.enqueue(0, other, Origin::Backlog);
    }
    s.enqueue(0, slow.clone(), Origin::Backlog);
    // As `run --all`: background files nobody asked for would not ask first.
    for id in 1..5 {
        assert!(s.request(work(id).id, &format!("key-{id}")));
    }
    let mut turn = a.turn(0);
    assert!(matches!(s.step(0, |q| turn.offer(q)), Step::Idle(_)));
    turn.finish(None);
    let (root, generation, _, _) = demand(&mut ex, 1);
    ex.refused(2, root, generation, Answer::Busy);
    let mut turn = a.turn(25);
    let Step::Start(t) = s.step(25, |q| turn.offer(q)) else {
        panic!("the slow file waits behind a refused lane")
    };
    assert_eq!((t.kind, t.files.as_slice()), (Kind::Slow, &[slow.id][..]));
    turn.finish(Some(&t));
}
