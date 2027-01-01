//! 032-1401. A refused question stands while nothing changes, and no start
//! comes earlier, later or in another order for it.
use squeal_scheduler::*;

const SLOW: u32 = 0;
const PAUSED: u32 = 1;

fn work(path: u32, key: u64) -> Work {
    let id = FileId { project: 0, path };
    Work::new(id, format!("key-{path}-{key}"), key, Lane(path % 2))
}

fn scheduler() -> Scheduler {
    let mut s = Scheduler::new(Policy::new(4, 12, Some(60_000)));
    s.configure_group(SLOW, Group::slow(Moment::Edit { quiet_ms: 300 }, 2));
    s.configure_group(PAUSED, Group::slow(Moment::Pause, 1));
    s
}

fn queued(files: u32) -> Planner {
    let mut s = scheduler();
    for path in 0..files {
        s.enqueue(0, work(path, 1), Origin::Backlog);
    }
    Planner::new(s)
}

/// One turn at `now`, all asks answered with `grant`: the step and its asks.
fn turn(p: &mut Planner, now: u64, grant: Option<Grant>) -> (Step, Vec<Ask>) {
    let mut asks = vec![];
    let ask = |ask| {
        asks.push(ask);
        grant
    };
    (p.plan(now, ask, |_, _, files| files.len()), asks)
}

#[test]
fn a_waiting_worktree_plans_once_and_asks_each_time() {
    let mut p = queued(3_000);
    let (_, first) = turn(&mut p, 0, None);
    assert!(!first.is_empty());
    for now in (25..2_000).step_by(25) {
        assert_eq!(
            turn(&mut p, now, None),
            (Step::Idle(Some(2_000)), first.clone())
        );
        assert!(p.is_refused(now));
    }
    assert_eq!(p.plans(), 1);
    // The plan named this time itself.
    assert!(!p.is_refused(2_000));
    turn(&mut p, 2_000, None);
    assert_eq!(p.plans(), 2);
}

#[test]
fn another_answer_makes_a_plan_and_no_ask_is_put_twice() {
    let wait = Grant {
        wait: true,
        ..Grant::local(0)
    };
    let mut p = queued(40);
    let (_, first) = turn(&mut p, 0, None);
    // Not yet an answer, and then a refusal again.
    turn(&mut p, 25, Some(wait));
    assert_eq!(p.plans(), 2);
    turn(&mut p, 50, None);
    assert_eq!(p.plans(), 3);
    // Room, at the first ask after it came.
    let (step, asks) = turn(&mut p, 75, Some(Grant::local(2)));
    assert!(matches!(step, Step::Start(_)), "{step:?}");
    assert_eq!(asks, first[..1]);
}

type Change = fn(&mut Planner);

#[test]
fn what_a_plan_reads_drops_the_question() {
    let id = |path| FileId { project: 0, path };
    let changes: [(&str, Change); 10] = [
        ("an edit", |p| p.enqueue(10, work(1, 2), Origin::Edit)),
        ("a new file", |p| {
            p.enqueue(10, work(90, 1), Origin::Backlog)
        }),
        ("a result", |p| {
            p.cached(work(1, 1));
        }),
        ("a file that is gone", |p| {
            p.forget(FileId {
                project: 0,
                path: 1,
            })
        }),
        ("somebody who waits", |p| {
            p.promote(
                10,
                &[FileId {
                    project: 0,
                    path: 7,
                }],
                5_000,
            )
        }),
        ("another order", |p| {
            p.move_up(&[(
                FileId {
                    project: 0,
                    path: 7,
                },
                "key-7-1",
            )]);
        }),
        ("a hold", |p| p.hold_until(Some(500))),
        ("an agent that rests", |p| p.set_idle(true)),
        ("load", |p| p.set_overloaded(SLOW, true)),
        ("another place", |p| {
            p.refresh_routes(|_| (Placement::Remote(None), Placement::Local))
        }),
    ];
    for (what, change) in changes {
        let mut p = queued(40);
        turn(&mut p, 0, None);
        change(&mut p);
        assert!(!p.is_refused(10), "{what}");
        turn(&mut p, 10, None);
        assert_eq!(p.plans(), 2, "{what}");
    }
    // A run that ended, or only started.
    let mut p = queued(40);
    let (step, _) = turn(&mut p, 0, Some(Grant::local(2)));
    let Step::Start(tier) = step else { panic!() };
    turn(&mut p, 10, None);
    assert!(!p.is_refused(10), "a run is under way");
    p.finish(tier.id, End::NotStarted, []);
    turn(&mut p, 20, None);
    assert!(p.is_refused(20));
    // Nothing moved here.
    p.refresh_routes(|_| (Placement::Local, Placement::Local));
    assert_eq!(p.peer_wait(20), None);
    assert!(p.state(id(1)).is_some());
    assert!(p.is_refused(20));
}

#[test]
fn a_shared_slot_of_a_group_is_tried_each_time() {
    let mut s = scheduler();
    let mut w = work(1, 1);
    w.group = Some(SLOW);
    s.enqueue(0, w, Origin::Backlog);
    let mut p = Planner::new(s);
    let grant = |ask: Ask| Some(Grant::local(ask.want));
    assert!(matches!(p.plan(0, grant, |_, _, _| 0), Step::Idle(_)));
    assert!(!p.is_refused(1));
}

#[test]
fn a_group_that_found_no_slot_ends_the_question_when_it_tries_again() {
    let mut s = scheduler();
    for path in 0..20 {
        s.enqueue(0, work(path, 1), Origin::Backlog);
    }
    let mut w = work(40, 1);
    w.group = Some(SLOW);
    s.enqueue(0, w, Origin::Backlog);
    assert!(s.request(
        FileId {
            project: 0,
            path: 40
        },
        "key-40-1"
    ));
    let mut p = Planner::new(s);
    let local = |ask: Ask| Some(Grant::local(ask.want));
    assert!(matches!(p.plan(0, local, |_, _, _| 0), Step::Idle(_)));
    // Until then the background may have the room, and has no answer yet.
    let wait = Grant {
        wait: true,
        ..Grant::local(0)
    };
    assert!(!turn(&mut p, 1, Some(wait)).1.is_empty());
    assert!(p.is_refused(999));
    assert!(!p.is_refused(1_000));
}

struct Random(u64);
impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % n
    }
}

/// One of the changes that reach a scheduler, the same for both.
fn change(s: &mut Scheduler, kind: u64, at: [u64; 3], now: u64, open: &mut Vec<Tier>) {
    let [a, b, c] = at;
    let id = FileId {
        project: 0,
        path: (a % 30) as u32,
    };
    let origin = [
        Origin::Edit,
        Origin::EditCatchUp,
        Origin::CatchUp,
        Origin::Backlog,
    ][(b % 4) as usize];
    let key = s.state(id).map(|(w, _)| w.key.clone()).unwrap_or_default();
    match kind {
        0..=4 => {
            let mut w = work(id.path, now + c % 3);
            w.duration_ms = (c % 5 > 0).then_some(c % 900 * 20);
            w.older = c % 7 == 0;
            w.many = c % 11 == 0;
            w.second = c % 13 == 0;
            w.group = [None, None, None, Some(SLOW), Some(PAUSED)][(c % 5) as usize];
            s.enqueue(now, w, origin);
        }
        5 => s.forget(id),
        6 => s.promote(now, &[id], now + b % 4_000),
        7 => drop(s.move_up(&[(id, key.as_str())])),
        8 => drop(s.request(id, &key)),
        9 => drop(s.defer(id, &key, now + b % 900)),
        10 => s.hold_until((b % 3 == 0).then_some(now + c % 400)),
        11 => s.set_idle([None, Some(true), Some(false)][(b % 3) as usize]),
        12 => s.set_overloaded(SLOW, b % 2 == 0),
        13 => s.note_revision(now),
        14 => s.release_all(),
        15 => s.remote_dormant(b % 40 == 0),
        16 => s.unlist(id),
        _ => {
            if !open.is_empty() {
                let tier = open.remove(a as usize % open.len());
                let end = [End::NotStarted, End::Lost][(b % 2) as usize];
                s.finish(tier.id, end, []);
            }
        }
    }
}

/// The pool's answer is a function of its room, as if it stood still between
/// two turns.
fn answer(ask: Ask, room: u64) -> Option<Grant> {
    match room {
        0..=5 => None,
        6 => Some(Grant {
            wait: true,
            ..Grant::local(0)
        }),
        7 => (ask.kind == Kind::Slow).then(|| Grant::local(ask.least)),
        n => Some(Grant::local(ask.want.min(n as usize - 7))),
    }
}

/// Two schedulers get the same changes and the same pool, and only one keeps
/// its question. Each turn has to ask the same and start the same.
#[test]
fn a_kept_question_changes_no_ask_and_no_start() {
    let (mut kept, mut all, mut starts) = (0, 0, 0);
    for seed in 1..=400 {
        let mut r = Random(u64::wrapping_mul(seed, 0x9e37_79b9_7f4a_7c15));
        let (mut p, mut s) = (Planner::new(scheduler()), scheduler());
        let (mut mine, mut theirs) = (vec![], vec![]);
        let (mut now, mut room, mut log) = (0, 0, vec![]);
        for _ in 0..400 {
            now += if r.below(40) == 0 {
                r.below(30_000)
            } else {
                1 + r.below(30)
            };
            if r.below(if seed % 2 == 0 { 6 } else { 30 }) == 0 {
                let (kind, at) = (
                    r.below(24),
                    [r.below(1 << 20), r.below(1 << 20), r.below(1 << 20)],
                );
                change(&mut p, kind, at, now, &mut mine);
                change(&mut s, kind, at, now, &mut theirs);
                log.push((now, kind, at));
            }
            // A run takes a while, and its end comes by itself.
            if r.below(8) == 0 {
                change(&mut p, 99, [0, seed, 0], now, &mut mine);
                change(&mut s, 99, [0, seed, 0], now, &mut theirs);
            }
            if r.below(30) == 0 {
                room = r.below(12);
            }
            let refuses = r.below(10) == 0;
            let (mut a, mut b) = (vec![], vec![]);
            let slots = |_: u32, _: usize, files: &[FileId]| if refuses { 0 } else { files.len() };
            let one = p.plan(
                now,
                |ask| {
                    a.push(ask);
                    answer(ask, room)
                },
                slots,
            );
            let two = s.step_with_slots(
                now,
                |ask| {
                    b.push(ask);
                    answer(ask, room)
                },
                slots,
            );
            let at = format!("seed {seed} at {now}, room {room}, last {:?}", log.last());
            assert_eq!(a, b, "{at}");
            assert_eq!(p.asks_idle(), s.asks_idle(), "{at}");
            all += 1;
            match (one, two) {
                (Step::Idle(one), Step::Idle(two)) => {
                    // Later than this it would plan too late.
                    let (one, two) = (one.unwrap_or(u64::MAX), two.unwrap_or(u64::MAX));
                    assert!(one <= two, "{at}: {one} {two}");
                }
                (Step::Start(one), Step::Start(two)) => {
                    assert_eq!(one, two, "{at}");
                    starts += 1;
                    mine.push(one);
                    theirs.push(two);
                }
                (one, two) => assert_eq!(one, two, "{at}"),
            }
        }
        kept += 400 - p.plans();
    }
    println!("{all} turns, {kept} of them without a plan, {starts} starts");
    assert!(kept > all / 8 && starts > 2_000, "{kept} {starts}");
}
