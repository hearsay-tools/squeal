//! Compare each decision, including offers that did not start anything, with
//! the full planner. A disabled index must never change scheduler policy.
use super::*;

fn file(i: u32, rev: u64, r: u32) -> Work {
    let mut w = Work::new(
        FileId {
            project: i % 2,
            path: i,
        },
        format!("{rev}-{i}"),
        rev,
        Lane(i % 3),
    );
    w.slot = Some(1);
    w.priority = match r % 5 {
        0 => Priority::Failing,
        1 => Priority::Edited,
        2 => Priority::Transitive,
        3 => Priority::Direct,
        _ => Priority::NeverRun,
    };
    w.duration_ms = (!r.is_multiple_of(9)).then_some(u64::from(r % 7) * 500);
    w.older = r.is_multiple_of(3);
    w.many = r.is_multiple_of(11);
    w.part = r % 2;
    w
}

fn drive(seed: u32, mut s: Scheduler) -> Vec<String> {
    let mut r = seed;
    let mut draw = || {
        r = r.wrapping_mul(1664525).wrapping_add(1013904223);
        r >> 8
    };
    let mut trace = Vec::new();
    let mut now = 0;
    let mut open = Vec::<Tier>::new();
    // Start half the traces inside a drain. Later mutations must switch
    // back to the full planner before they can affect any offer or wake.
    let plain = seed.is_multiple_of(2);
    for i in 0..96 {
        let origin = if draw() % 3 == 0 {
            Origin::CatchUp
        } else {
            Origin::Backlog
        };
        let mut work = file(i, 0, draw());
        if plain {
            work.lane = Lane(0);
            work.many = false;
            s.enqueue(0, work, Origin::Backlog);
            if draw() % 3 == 0 {
                s.request(
                    FileId {
                        project: i % 2,
                        path: i,
                    },
                    &format!("0-{i}"),
                );
            }
        } else {
            s.enqueue(0, work, origin);
        }
    }
    for tick in 1..=240 {
        now += u64::from(draw() % 6);
        let w = file(draw() % 96, tick, draw());
        let id = w.id;
        let key = s.state(id).map(|(w, _)| w.key.clone()).unwrap_or_default();
        if tick > 24 && tick < 160 {
            match draw() % 20 {
                0 => s.promote(now, &[id], now + 20),
                1 => {
                    s.move_up(&[(id, &key)]);
                }
                2 => {
                    s.defer(id, &key, now + u64::from(draw() % 60));
                }
                3 => s.forget(id),
                4 => {
                    s.cached(w);
                }
                5 => s.enqueue(now, w, Origin::Edit),
                6 => s.enqueue(now, w, Origin::Backlog),
                7 => s.hold_until(Some(now + 4)),
                8 => {
                    s.request(id, &key);
                }
                9 => s.refresh_routes(|w| {
                    let route = if (w.id.path + draw()).is_multiple_of(9) {
                        Placement::Remote(Some(1))
                    } else {
                        Placement::Local
                    };
                    (route, Placement::Local)
                }),
                10 => {
                    let aside = s.set_aside(|id| id.path % 2 == 0);
                    s.take_back(aside);
                }
                11 => {
                    let ids = s.queued().map(|w| w.id).collect::<Vec<_>>();
                    s.promote(now, &ids, now + 10);
                }
                12 if !open.is_empty() => {
                    let mut moved = file(open[0].files[0].path, tick, draw());
                    moved.priority = Priority::Failing;
                    s.enqueue(now, moved, Origin::Backlog);
                }
                13 => {
                    let mut other = w;
                    other.slot = None;
                    s.enqueue(now, other, Origin::Backlog);
                }
                _ => (),
            }
        }
        if !open.is_empty() && draw() % 4 != 0 {
            let at = draw() as usize % open.len();
            if draw() % 5 == 0 {
                s.answered(open[at].id);
            } else {
                let tier = open.swap_remove(at);
                let (end, report) = match draw() % 16 {
                    0 => (End::NotStarted, None),
                    1 => (End::Returned, None),
                    2 => (End::TimedOut, None),
                    3 => (End::Completed, Some(Report::Unstable)),
                    _ => (End::Completed, Some(Report::Accepted)),
                };
                s.took(tier.id, now);
                s.finish(
                    tier.id,
                    end,
                    tier.files
                        .into_iter()
                        .filter_map(|id| report.map(|r| (id, r))),
                );
            }
        }
        let step = s.step(now, |a| {
            trace.push(format!("{a:?}"));
            match draw() % 8 {
                0 => None,
                1 => Some(Grant {
                    wait: true,
                    ..Grant::local(0)
                }),
                _ => Some(Grant::local(a.want)),
            }
        });
        trace.push(format!(
            "{step:?} {} {} {:?}",
            s.slots_go_on(now),
            s.edit_is_due(now),
            s.shown
        ));
        match step {
            Step::Start(t) => open.push(t),
            Step::Cancel(run, _) => {
                open.retain(|t| t.id != run);
                s.finish(run, End::Cancelled, []);
            }
            Step::Idle(_) => (),
        }
    }
    trace.push(format!("{:?}", s.unfinished().collect::<Vec<_>>()));
    trace
}

#[test]
fn randomized() {
    for seed in 0..128 {
        let policy = Policy::new(1 + (seed as usize / 2) % 4, 64, Some(40));
        // Unused lane: its 20 s quiet period disables indexing but holds
        // none of the files. The trace advances at most 1,200 ms.
        let mut reference = Scheduler::new(policy);
        reference.quiet.cancelled(0, Lane(u32::MAX));
        let expected = drive(seed, reference);
        let actual = drive(seed, Scheduler::new(policy));
        assert_eq!(expected.len(), actual.len(), "seed {seed}");
        for (i, (a, b)) in expected.iter().zip(actual).enumerate() {
            assert_eq!(a, &b, "seed {seed}, event {i}");
        }
    }
}

#[test]
fn denied_heads_survive_another_lanes_start_and_a_deferred_file_wins_on_time() {
    let mut s = Scheduler::new(Policy::new(4, 64, None));
    let [a, b, c, d] = [0, 3, 1, 6].map(|i| file(i, 0, 5));
    let ids = [a.id, b.id, c.id, d.id];
    for w in [a, b, c, d] {
        s.enqueue(0, w, Origin::Backlog);
    }
    assert!(s.defer(ids[0], "0-0", 10));
    let mut offers = Vec::new();
    let Step::Start(t) = s.step(1, |a| {
        offers.push(a.lane);
        (a.lane == Lane(1)).then(|| Grant::local(1))
    }) else {
        panic!()
    };
    assert_eq!(offers, [Lane(0), Lane(1)]);
    assert_eq!(t.files, [ids[2]]);
    s.finish(t.id, End::Completed, [(ids[2], Report::Accepted)]);
    assert!(!s.files.indexed());
    assert_eq!(s.step(9, |_| None), Step::Idle(Some(10)));
    assert!(!s.files.indexed());
    for id in [ids[0], ids[1], ids[3]] {
        let Step::Start(t) = s.step(10, |_| Some(Grant::local(1))) else {
            panic!()
        };
        assert_eq!(t.files, [id]);
        s.finish(t.id, End::Completed, [(id, Report::Accepted)]);
    }
    assert_eq!(s.step(10, |_| panic!()), Step::Idle(None));
}

#[test]
fn equal_ranks_from_another_scheduler_keep_the_full_planners_tie_order() {
    check_tie(Lane(0)); // equal ranks across two lanes
    check_tie(Lane(1)); // only the duplicate rank prevents reuse
}

fn check_tie(other: Lane) {
    let policy = Policy::new(4, 64, None);
    let mut old = Scheduler::new(policy);
    let mut first = file(0, 0, 5);
    first.lane = Lane(1);
    let id = first.id;
    old.enqueue(0, first, Origin::Backlog);
    let aside = old.set_aside(|_| false);

    let mut fresh = Scheduler::new(policy);
    let mut second = file(1, 0, 5);
    second.lane = other;
    fresh.enqueue(0, second, Origin::Backlog);
    fresh.number_after(&old);
    fresh.take_back(aside);
    let Step::Start(t) = fresh.step(1, |a| {
        assert_eq!(a.lane, Lane(1));
        Some(Grant::local(1))
    }) else {
        panic!()
    };
    assert_eq!(t.files, [id]);
    assert!(!fresh.files.indexed());
}

#[test]
fn only_an_uninterrupted_local_backlog_keeps_its_order() {
    let mut s = Scheduler::new(Policy::new(4, 64, None));
    let [a, b, c] = [0, 3, 6].map(|i| file(i, 0, 8));
    let ids = [a.id, b.id, c.id];
    for w in [a, b, c] {
        s.enqueue(0, w, Origin::Backlog);
    }
    let start = |s: &mut Scheduler| {
        let Step::Start(t) = s.step(1, |_| Some(Grant::local(1))) else {
            panic!()
        };
        t
    };
    assert_eq!(s.step(0, |_| None), Step::Idle(Some(2000)));
    assert!(s.files.indexed());
    let old = start(&mut s);
    assert_eq!(old.files, [ids[0]]);
    assert!(s.files.indexed());
    // Rekey the head while it is still running. A late acceptance of
    // the old key must neither settle nor admit the replacement early.
    let mut replacement = file(0, 1, 5);
    replacement.priority = Priority::Failing;
    s.enqueue(1, replacement, Origin::Backlog);
    assert!(!s.files.indexed());
    let next = start(&mut s);
    assert_eq!(next.files, [ids[1]]);
    assert!(!s.files.indexed());
    s.finish(old.id, End::Completed, [(ids[0], Report::Accepted)]);
    s.finish(next.id, End::Completed, [(ids[1], Report::Accepted)]);
    let fresh = start(&mut s);
    assert_eq!(fresh.files, [ids[0]]);
    assert_eq!(s.selected(fresh.id, ids[0]).unwrap().key, "1-0");
    assert!(s.files.indexed());
    s.finish(fresh.id, End::NotStarted, []);
    assert!(!s.files.indexed());
    assert_eq!(s.step(1, |_| None), Step::Idle(Some(2001)));
    assert!(s.files.indexed());
    s.refresh_routes(|_| (Placement::Remote(Some(1)), Placement::Local));
    assert!(!s.files.indexed());
    assert_eq!(start(&mut s).allocation, Allocation::Remote(Some(1)));
    assert!(!s.files.indexed());
}
