//! 032-574: which file an asked group starts next. The background waits for
//! that file only, so a file that cannot start never stops everything.
use squeal_scheduler::*;

fn work(path: u32) -> Work {
    Work {
        duration_ms: Some(1_000),
        ..Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0))
    }
}
fn away(w: Work) -> Work {
    Work {
        placement: Placement::Remote(Some(1)),
        promoted_placement: Placement::Remote(Some(1)),
        ..w
    }
}
fn step(s: &mut Scheduler, now: u64) -> Step {
    s.step(now, |_| Some(Grant::local(1)))
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    match step(s, now) {
        Step::Start(t) => t,
        other => panic!("expected a tier at {now}, got {other:?}"),
    }
}
fn complete(s: &mut Scheduler, t: &Tier) {
    let files = t.files.iter().map(|&id| (id, Report::Accepted));
    assert!(s.finish(t.id, End::Completed, files));
}
fn manual(floor: usize) -> Group {
    Group {
        workers_per_file: floor,
        ..Group::slow(Moment::Manual, 1)
    }
}
fn scheduler(policies: &[(u32, Group)]) -> Scheduler {
    let mut s = Scheduler::new(Policy::new(4, 50, None));
    for (id, policy) in policies {
        s.configure_group(*id, policy.clone());
    }
    s
}
fn background(s: &mut Scheduler, now: u64) {
    for n in 100..400 {
        s.enqueue(now, work(n), Origin::Backlog);
    }
}
fn ask(s: &mut Scheduler, now: u64, group: u32, w: Work) {
    let (id, key, group) = (w.id, w.key.clone(), Some(group));
    s.enqueue(now, Work { group, ..w }, Origin::Backlog);
    assert!(s.request(id, &key));
}
/// Is background work next?
fn background_goes_on(s: &mut Scheduler, now: u64) {
    let t = start(s, now);
    assert_eq!(t.kind, Kind::Backlog);
    let next = step(s, now);
    assert!(matches!(next, Step::Idle(_)), "{next:?}");
    complete(s, &t);
}

/// The first file goes to a machine with too little room for it. The second
/// one runs here, so it is next, and after it nothing waits for the first.
#[test]
fn a_file_without_a_place_lets_the_next_one_go() {
    let mut s = scheduler(&[(1, manual(2))]);
    background(&mut s, 0);
    let run = start(&mut s, 0);
    ask(&mut s, 1, 1, away(work(1)));
    ask(&mut s, 1, 1, work(2));
    assert_eq!(step(&mut s, 1), Step::Cancel(run.id, Cancel::Backlog));
    assert!(s.finish(run.id, End::Cancelled, []));
    let t = start(&mut s, 2);
    assert_eq!((&t.files[..], t.kind), (&[work(2).id][..], Kind::Slow));
    complete(&mut s, &t);
    background_goes_on(&mut s, 30_000);
}

/// Two files or two groups, one start after the other lost before it ran.
/// Each gets its three, and then the background goes on.
#[test]
fn a_lost_file_does_not_live_on_the_starts_of_the_next_one() {
    for second in [1, 2] {
        let mut s = scheduler(&[(1, manual(1)), (2, manual(1))]);
        ask(&mut s, 0, 1, work(1));
        ask(&mut s, 0, second, work(2));
        background(&mut s, 0);
        let mut starts = vec![];
        for n in 0..6 {
            let t = start(&mut s, n * 40_000);
            assert_eq!(t.kind, Kind::Slow, "start {n}");
            starts.push(t.files[0].path);
            assert!(s.finish(t.id, End::NotStarted, []));
        }
        assert_eq!(starts, [1, 1, 1, 2, 2, 2]);
        for now in 6..12 {
            background_goes_on(&mut s, now * 40_000);
        }
        // Nothing else is left: they are tried in turn, and one can recover.
        let t = start(&mut s, 500_000);
        assert_eq!(t.files, [work(1).id]);
        assert!(s.finish(t.id, End::NotStarted, []));
        if second == 1 {
            assert_eq!(start(&mut s, 540_000).files, [work(2).id]);
        }
    }
}

/// A group that runs by itself has files left and comes first in the policy.
/// The asked one waits for its open run only.
#[test]
fn an_asked_group_goes_before_the_other_files_of_a_group_that_runs_by_itself() {
    let quiet = Group {
        after_fast: false,
        ..Group::slow(Moment::Edit { quiet_ms: 0 }, 1)
    };
    let mut s = scheduler(&[(1, quiet), (2, manual(1))]);
    for n in 1..4 {
        let w = work(n);
        s.enqueue(
            0,
            Work {
                group: Some(1),
                ..w
            },
            Origin::Backlog,
        );
    }
    let own = start(&mut s, 0);
    assert_eq!(own.files, [work(1).id]);
    ask(&mut s, 1, 2, work(9));
    background(&mut s, 1);
    assert!(matches!(step(&mut s, 1), Step::Idle(_)));
    complete(&mut s, &own);
    assert_eq!(start(&mut s, 2).files, [work(9).id]);
}

/// The time that a group already waited under load is kept while it is empty
/// and comes after a group with work, as before 032-574.
#[test]
fn a_group_that_follows_keeps_the_time_it_waited() {
    let first = Group::slow(Moment::Pause, 1);
    let loaded = Group {
        after: vec![1],
        max_defer_ms: Some(60_000),
        ..Group::slow(Moment::Edit { quiet_ms: 0 }, 1)
    };
    let mut s = scheduler(&[(1, first), (2, loaded)]);
    s.set_overloaded(2, true);
    let of = |n, group| Work {
        group: Some(group),
        ..work(n)
    };
    s.enqueue(0, of(2, 2), Origin::Backlog);
    assert!(matches!(step(&mut s, 0), Step::Idle(_)));
    s.enqueue(20_000, of(1, 1), Origin::Backlog);
    s.forget(work(2).id);
    assert!(matches!(step(&mut s, 20_000), Step::Idle(_)));
    s.enqueue(21_000, of(3, 2), Origin::Backlog);
    s.forget(work(1).id);
    for now in [21_000, 60_999] {
        assert!(matches!(step(&mut s, now), Step::Idle(_)), "at {now}");
    }
    assert_eq!(start(&mut s, 61_000).files, [work(3).id]);
}

/// Two asked groups in any mix of places, widths and hosts, whose starts can
/// end in any way: the background always gets to its end.
#[test]
fn nothing_about_an_asked_group_stops_the_background_for_good() {
    for seed in 1..500_u64 {
        let mut state = seed;
        let mut roll = |n: u64| {
            state = state.wrapping_mul(6_364_136_223_846_793_005);
            state = state.wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % n
        };
        let policy = |r: &mut dyn FnMut(u64) -> u64, after: Vec<u32>| Group {
            after,
            after_fast: r(2) == 0,
            max_parallel: 1 + r(3) as usize,
            ..manual(1 + r(2) as usize)
        };
        let after = if roll(3) == 0 { vec![1] } else { vec![] };
        let first = policy(&mut roll, vec![]);
        let mut s = scheduler(&[(1, first), (2, policy(&mut roll, after))]);
        let mut place = |mut w: Work| {
            if roll(2) == 0 {
                w = away(w);
            }
            (w.part, w.alone) = (roll(2) as u32, roll(2) == 0);
            w.lane = Lane(w.part);
            w
        };
        for n in 1..6 {
            ask(&mut s, 0, 1 + n % 2, place(work(n)));
        }
        for n in 100..140 {
            s.enqueue(0, place(work(n)), Origin::Backlog);
        }
        let (mut now, mut steps) = (0, 0);
        while s.queued().any(|w| w.group.is_none()) {
            steps += 1;
            assert!(steps < 500, "seed {seed}: no end");
            match step(&mut s, now) {
                Step::Start(_) => (),
                Step::Cancel(id, _) => assert!(s.finish(id, End::Cancelled, [])),
                Step::Idle(_) => {
                    let open = s.running().next().cloned();
                    let t = open.unwrap_or_else(|| panic!("seed {seed}: stopped at {now}"));
                    let lost = [End::NotStarted, End::Cancelled, End::Returned];
                    match roll(6) as usize {
                        n if t.kind == Kind::Slow && n < 3 => {
                            assert!(s.finish(t.id, lost[n], []));
                        }
                        _ => complete(&mut s, &t),
                    }
                    // Past the wait for quiet after a cut.
                    now += 30_000;
                }
            }
        }
    }
}
