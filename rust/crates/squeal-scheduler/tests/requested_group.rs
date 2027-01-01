//! 032-574: a group that somebody asked for gets its turn before background
//! work, and that work gives way only when the group can then start.
use squeal_scheduler::*;

const GROUP: u32 = 1;

fn work(path: u32) -> Work {
    Work {
        duration_ms: Some(1_000),
        ..Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0))
    }
}
fn manual(path: u32) -> Work {
    Work {
        group: Some(GROUP),
        ..work(path)
    }
}
fn away(w: Work) -> Work {
    Work {
        placement: Placement::Remote(Some(1)),
        promoted_placement: Placement::Remote(Some(1)),
        ..w
    }
}
fn scheduler() -> Scheduler {
    let mut s = Scheduler::new(Policy::new(4, 50, None));
    s.configure_group(GROUP, Group::slow(Moment::Manual, 1));
    s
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
fn idle(s: &mut Scheduler, now: u64) {
    let next = step(s, now);
    assert!(matches!(next, Step::Idle(_)), "{next:?} at {now}");
}
fn complete(s: &mut Scheduler, t: &Tier) {
    let files = t.files.iter().map(|&id| (id, Report::Accepted));
    assert!(s.finish(t.id, End::Completed, files));
}
/// A long background queue whose first run is open.
fn background(s: &mut Scheduler, place: fn(Work) -> Work) -> Tier {
    for n in 100..400 {
        s.enqueue(0, place(work(n)), Origin::Backlog);
    }
    let t = start(s, 0);
    assert_eq!(t.kind, Kind::Backlog);
    t
}
fn ask(s: &mut Scheduler, now: u64, w: &Work, origin: Origin) {
    s.enqueue(now, w.clone(), origin);
    assert!(s.request(w.id, &w.key));
}

/// Requested beside an open run with minutes of work behind it. Queued by an
/// edit or by the request itself, all its files run before the rest.
#[test]
fn an_asked_group_starts_before_the_waiting_background_work() {
    for origin in [Origin::Edit, Origin::Backlog] {
        let mut s = scheduler();
        let run = background(&mut s, |w| w);
        for n in 1..4 {
            ask(&mut s, 1, &manual(n), origin);
        }
        assert_eq!(step(&mut s, 1), Step::Cancel(run.id, Cancel::Backlog));
        idle(&mut s, 1);
        assert!(s.finish(run.id, End::Cancelled, []));
        for n in 1..4 {
            // Past the 20 s wait after the cut, so only the group holds it.
            let now = u64::from(n) * 30_000;
            let t = start(&mut s, now);
            assert_eq!((t.kind, &t.files[..]), (Kind::Slow, &[work(n).id][..]));
            if n < 3 {
                idle(&mut s, now + 25_000);
            }
            complete(&mut s, &t);
        }
        assert_eq!(start(&mut s, 200_000).kind, Kind::Backlog);
        idle(&mut s, 200_001);
    }
}

/// The review's probe: 300 files of a second each behind the open run.
#[test]
fn an_asked_group_does_not_wait_for_the_whole_background_queue() {
    let mut s = Scheduler::new(Policy::new(3, 20, Some(600_000)));
    s.configure_group(GROUP, Group::slow(Moment::Manual, 1));
    let mut run = background(&mut s, |w| w);
    ask(&mut s, 1, &manual(1), Origin::Edit);
    let mut now = 1;
    for _ in 0..30 {
        match step(&mut s, now) {
            Step::Cancel(id, _) => assert!(s.finish(id, End::Cancelled, [])),
            Step::Start(t) if t.kind == Kind::Slow => {
                assert!(now < 20_000, "started at {now}");
                return;
            }
            Step::Start(t) => run = t,
            Step::Idle(_) => {
                now = run.estimated_end as u64;
                complete(&mut s, &run);
            }
        }
    }
    panic!("the group never started");
}

/// Remote work and work here do not take each other's room. The group starts
/// beside the run, and the rest of the background goes on after it.
#[test]
fn a_run_that_is_not_in_the_way_is_not_cut() {
    let places: [fn(Work) -> Work; 2] = [|w| w, away];
    for (run_at, group_at) in [(0, 1), (1, 0), (1, 1)] {
        let mut s = scheduler();
        let run = background(&mut s, places[run_at]);
        ask(&mut s, 1, &places[group_at](manual(1)), Origin::Edit);
        ask(&mut s, 1, &places[group_at](manual(2)), Origin::Edit);
        let first = start(&mut s, 1);
        assert_eq!(first.files, [work(1).id]);
        complete(&mut s, &run);
        // Its next background run starts beside the group too.
        assert_eq!(start(&mut s, 2).kind, Kind::Backlog);
        idle(&mut s, 3);
        complete(&mut s, &first);
        assert_eq!(start(&mut s, 4).files, [work(2).id]);
    }
}

/// Nothing gives way for a group that could not follow, and the background
/// goes on. Once the group can start, one run is cut for it.
#[test]
fn a_run_is_not_cut_for_a_group_that_cannot_start_yet() {
    type Bar = fn(&mut Scheduler);
    let cases: [(&str, Bar, Bar); 3] = [
        (
            "its claim is held elsewhere",
            |s| assert!(s.defer(work(1).id, "k1", 90_000)),
            |s| assert!(s.defer(work(1).id, "k1", 0)),
        ),
        (
            "it follows a group that still has work",
            |s| {
                s.configure_group(2, Group::slow(Moment::Pause, 1));
                let after = vec![2];
                let policy = Group::slow(Moment::Manual, 1);
                s.configure_group(GROUP, Group { after, ..policy });
                let mut w = work(2);
                w.group = Some(2);
                s.enqueue(1, w, Origin::Backlog);
            },
            |s| s.forget(work(2).id),
        ),
        (
            "an edit of another lane is not done",
            |s| {
                let mut w = work(3);
                w.lane = Lane(1);
                s.enqueue(1, w, Origin::Edit);
                assert_eq!(start(s, 1).kind, Kind::Edit);
            },
            |s| {
                let edit = s.running().find(|t| t.kind == Kind::Edit).unwrap().clone();
                complete(s, &edit);
            },
        ),
    ];
    for (name, bar, lift) in cases {
        let mut s = scheduler();
        let mut run = background(&mut s, |w| w);
        ask(&mut s, 1, &manual(1), Origin::Edit);
        bar(&mut s);
        for now in [2, 30_000, 60_000] {
            let next = step(&mut s, now);
            assert!(matches!(next, Step::Idle(_)), "{name}: {next:?}");
            complete(&mut s, &run);
            run = start(&mut s, now);
            assert_eq!(run.kind, Kind::Backlog, "{name}");
        }
        lift(&mut s);
        let cut = Step::Cancel(run.id, Cancel::Backlog);
        assert_eq!(step(&mut s, 60_001), cut, "{name}");
        assert!(s.finish(run.id, End::Cancelled, []));
        assert_eq!(start(&mut s, 60_002).files, [work(1).id], "{name}");
    }
}

/// A remote machine with too little room for one of its files, and a remote
/// lane that is shut: the open run goes on.
#[test]
fn a_run_is_not_cut_for_a_group_without_a_place() {
    let mut s = scheduler();
    let mut wide = Group::slow(Moment::Manual, 1);
    wide.workers_per_file = 2;
    s.configure_group(GROUP, wide);
    let run = background(&mut s, away);
    ask(&mut s, 1, &away(manual(1)), Origin::Edit);
    idle(&mut s, 1);
    complete(&mut s, &run);
    let next = start(&mut s, 2);
    assert_eq!(next.kind, Kind::Backlog);
    s.enqueue(3, manual(2), Origin::Edit);
    assert!(s.request(work(2).id, "k2"));
    s.remote_dormant(true);
    idle(&mut s, 3);
    s.remote_dormant(false);
    // This remote run is not in the way of a group that runs here.
    assert_eq!(start(&mut s, 4).files, [work(2).id]);
}

/// A start that fails before it runs, each time: after three the background
/// goes on, and asking again gives the group its turn back.
#[test]
fn a_group_whose_starts_are_lost_does_not_cut_again_and_again() {
    let mut s = scheduler();
    let mut run = background(&mut s, |w| w);
    ask(&mut s, 1, &manual(1), Origin::Edit);
    let (mut now, mut cuts, mut lost) = (1, 0, 0);
    while now < 1_000_000 {
        match step(&mut s, now) {
            Step::Cancel(id, _) => {
                cuts += 1;
                assert!(s.finish(id, End::Cancelled, []));
            }
            Step::Start(t) if t.kind == Kind::Slow => {
                lost += 1;
                assert!(s.finish(t.id, End::NotStarted, []));
                assert!(s.defer(work(1).id, "k1", now + 40_000));
            }
            Step::Start(t) => run = t,
            Step::Idle(at) => {
                now = at.unwrap_or(run.estimated_end as u64).max(now + 1);
                if now >= run.estimated_end as u64 && s.running().any(|t| t.id == run.id) {
                    complete(&mut s, &run);
                }
            }
        }
    }
    assert!((1..=3).contains(&cuts), "{cuts} cuts");
    assert!(lost > 3, "it still starts when there is room: {lost}");
    assert_eq!(s.queued().filter(|w| w.group.is_none()).count(), 0);

    s.enqueue(now, work(50), Origin::Backlog);
    let t = start(&mut s, now + 50_000);
    assert_eq!(t.kind, Kind::Backlog);
    idle(&mut s, now + 50_000);
    assert!(s.request(work(1).id, "k1"));
    let cut = Step::Cancel(t.id, Cancel::Backlog);
    assert_eq!(step(&mut s, now + 50_000), cut);
}

/// What a person waits for already keeps its place: edits, a named wait and
/// the files of `run --all`.
#[test]
fn edits_named_files_and_run_all_keep_their_place() {
    let mut s = scheduler();
    let run = background(&mut s, |w| w);
    ask(&mut s, 1, &manual(1), Origin::Edit);
    s.enqueue(1, work(9), Origin::Edit);
    assert_eq!(step(&mut s, 1), Step::Cancel(run.id, Cancel::Backlog));
    assert!(s.finish(run.id, End::Cancelled, []));
    let edit = start(&mut s, 2);
    assert_eq!((edit.kind, edit.files[0]), (Kind::Edit, work(9).id));
    s.promote(3, &[work(300).id], u64::MAX);
    complete(&mut s, &edit);
    let named = start(&mut s, 4);
    assert_eq!((named.kind, named.files.len()), (Kind::Batch, 1));
    complete(&mut s, &named);
    assert_eq!(start(&mut s, 5).files, [work(1).id]);

    let mut s = scheduler();
    let run = background(&mut s, |w| w);
    ask(&mut s, 1, &manual(1), Origin::Backlog);
    let all: Vec<_> = s.queued().cloned().collect();
    s.promote(1, &run.files[..1], u64::MAX);
    for w in &all {
        assert!(s.request(w.id, &w.key));
    }
    idle(&mut s, 1);
    complete(&mut s, &run);
    for now in 2..7 {
        let rest = start(&mut s, now);
        assert_eq!(rest.kind, Kind::Backlog);
        idle(&mut s, now);
        complete(&mut s, &rest);
    }
    assert_eq!(start(&mut s, 7).kind, Kind::Slow);
}

#[test]
fn a_busy_group_is_one_wait_not_a_poll_per_file_and_does_not_hold_edits() {
    let mut s = scheduler();
    for i in 1..=137 {
        s.enqueue(0, manual(i), Origin::Backlog);
    }
    let grant = |_: Ask| Some(Grant::local(4));
    let never = |_: u32, _: usize, _: &[FileId]| panic!("no slot attempt due");
    assert_eq!(s.step_with_slots(0, grant, never), Step::Idle(None));
    for i in 1..=137 {
        let w = manual(i);
        assert!(s.request(w.id, &w.key));
    }
    let mut calls = 0;
    s.step_with_slots(1, grant, |_, n, files| {
        assert_eq!((n, files.len()), (1, 1));
        calls += 1;
        0
    });
    assert_eq!(calls, 1);
    for now in 2..1001 {
        assert_eq!(s.step_with_slots(now, grant, never), Step::Idle(Some(1001)));
    }
    for (n, origin) in [(200, Origin::Edit), (201, Origin::Backlog)] {
        s.enqueue(1000, work(n), origin);
        let Step::Start(t) = s.step_with_slots(1000, grant, never) else {
            panic!("held {origin:?}")
        };
        assert_eq!(t.files, [work(n).id]);
        complete(&mut s, &t);
    }
    assert_eq!(start(&mut s, 1001).kind, Kind::Slow);
}

#[test]
fn a_partial_group_slot_only_spends_the_workers_it_starts() {
    let mut s = scheduler();
    let mut policy = Group::slow(Moment::Edit { quiet_ms: 0 }, 3);
    policy.workers_per_file = 2;
    s.configure_group(GROUP, policy);
    for i in 1..4 {
        s.enqueue(0, manual(i), Origin::Backlog);
    }
    let step = s.step_with_slots(
        0,
        |a| Some(Grant::local(a.want)),
        |_, n, files| {
            assert_eq!((n, files.len()), (3, 3));
            2
        },
    );
    let Step::Start(t) = step else {
        panic!("{step:?}")
    };
    assert_eq!(t.files.len(), 2);
    assert_eq!(t.allocation, Allocation::Local(4));
}

/// 032-1407: the last process of a group still ends, so the next one waits. It
/// cuts nothing for a place meanwhile, and an edit does not wait.
#[test]
fn a_held_group_starts_nothing_and_nothing_else_waits() {
    let mut s = scheduler();
    let run = background(&mut s, |w| w);
    assert!(s.hold_groups(true));
    assert!(!s.hold_groups(true));
    ask(&mut s, 1, &manual(1), Origin::Edit);
    idle(&mut s, 1);
    s.enqueue(2, work(50), Origin::Edit);
    assert_eq!(step(&mut s, 2), Step::Cancel(run.id, Cancel::Backlog));
    assert!(s.finish(run.id, End::Cancelled, []));
    let edit = start(&mut s, 2);
    assert_eq!((edit.kind, edit.files[0]), (Kind::Edit, work(50).id));
    complete(&mut s, &edit);
    assert!(s.hold_groups(false));
    assert_eq!(start(&mut s, 3).files, [manual(1).id]);
}
