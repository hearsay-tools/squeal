//! 032-560: what changed before the daemon started waits behind newer edits.
use squeal_scheduler::*;

fn work(path: u32) -> Work {
    let id = FileId { project: 0, path };
    Work::new(id, format!("key-{path}"), 1, Lane(0))
}

fn start(s: &mut Scheduler, now: u64) -> Tier {
    match s.step(now, |ask| Some(Grant::local(ask.want))) {
        Step::Start(run) => run,
        other => panic!("expected a tier, got {other:?}"),
    }
}

/// It is an edit's work, behind
/// each newer edit and before the backlog. A named wait still moves it up.
#[test]
fn older_edits_wait_for_newer_ones() {
    let queue = |named: bool| {
        let mut s = Scheduler::new(Policy::new(3, 10, None));
        for i in 0..4 {
            let mut w = work(i);
            w.older = i < 2;
            w.priority = if w.older {
                Priority::Failing
            } else {
                Priority::Transitive
            };
            s.enqueue(0, w, Origin::Edit);
        }
        s.enqueue(0, work(4), Origin::Backlog);
        if named {
            s.promote(0, &[work(1).id], 1_000);
        }
        let mut order = vec![];
        while let Step::Start(run) = s.step(0, |ask| Some(Grant::local(ask.want))) {
            order.push(run.files.iter().map(|f| f.path).collect::<Vec<_>>());
            let files = run.files.iter().map(|f| (*f, Report::Accepted));
            assert!(s.finish(run.id, End::Completed, files));
        }
        order
    };
    assert_eq!(queue(false), [vec![2, 3, 0], vec![1, 4]]);
    assert_eq!(queue(true)[0], [1]);
}

/// What the last daemon left can be what hung there. An edit's results would
/// wait for it in the same run (032-783).
#[test]
fn what_a_restart_found_waiting_takes_no_place_in_an_edits_run() {
    for left in [false, true] {
        let mut s = Scheduler::new(Policy::new(3, 10, None));
        for i in [1, 2] {
            s.enqueue(0, work(i), Origin::Backlog);
            if left {
                s.left_waiting(work(i).id);
            }
        }
        s.enqueue(0, work(3), Origin::Edit);
        let mut order = vec![];
        while let Step::Start(run) = s.step(0, |ask| Some(Grant::local(ask.want))) {
            order.push(run.files.iter().map(|f| f.path).collect::<Vec<_>>());
            let files = run.files.iter().map(|f| (*f, Report::Accepted));
            assert!(s.finish(run.id, End::Completed, files));
        }
        let expected = match left {
            false => vec![vec![3, 1, 2]],
            true => vec![vec![3], vec![1, 2]],
        };
        assert_eq!(order, expected);
    }
}

fn older(path: u32, origin: Origin) -> (Work, Origin) {
    let mut w = work(path);
    (w.older, w.priority) = (true, Priority::Failing);
    (w, origin)
}

/// The files of `n` runs of one file each, with a new edit during every run.
fn beside_fresh_edits(s: &mut Scheduler, n: u32) -> Vec<u32> {
    let mut order = vec![];
    for i in 0..n {
        let run = start(s, 0);
        order.push(run.files[0].path);
        s.enqueue(0, work(100 + i), Origin::Edit);
        let files = run.files.iter().map(|f| (*f, Report::Accepted));
        assert!(s.finish(run.id, End::Completed, files));
    }
    order
}

/// Edits that never stop keep four tiers of five. The fifth is for what
/// waits: first what changed before the start, then the backlog.
#[test]
fn older_work_gets_the_turn_beside_edits_that_never_stop() {
    for origin in [Origin::Edit, Origin::CatchUp] {
        let mut s = Scheduler::new(Policy::new(1, 1, None));
        for (w, origin) in [older(0, origin), older(1, origin)] {
            s.enqueue(0, w, origin);
        }
        s.enqueue(0, work(2), Origin::Backlog);
        s.enqueue(0, work(99), Origin::Edit);
        let order = beside_fresh_edits(&mut s, 15);
        let at = |p| order.iter().position(|&f| f == p);
        assert_eq!([at(0), at(1), at(2)], [Some(4), Some(9), Some(14)]);
    }
}

/// Its turn needs no permit, like any edit's work, so a busy host cannot
/// refuse it for ever.
#[test]
fn older_edits_have_their_turn_on_a_full_host() {
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    let (w, origin) = older(0, Origin::Edit);
    s.enqueue(0, w, origin);
    let mut order = vec![];
    for i in 0..5 {
        s.enqueue(0, work(100 + i), Origin::Edit);
        let Step::Start(run) = s.step(0, |_| None) else {
            panic!("an edit waits for a permit")
        };
        assert_eq!(run.kind, Kind::Edit);
        order.push(run.files[0].path);
        s.finish(run.id, End::Completed, [(run.files[0], Report::Accepted)]);
    }
    assert_eq!(order, [100, 101, 102, 103, 0]);
}

/// Without a newer edit the older ones are the edits: the backlog has its turn.
#[test]
fn older_edits_alone_share_with_the_backlog() {
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    for i in 0..6 {
        let (w, origin) = older(i, Origin::Edit);
        s.enqueue(0, w, origin);
    }
    s.enqueue(0, work(9), Origin::Backlog);
    let mut order = vec![];
    while let Step::Start(run) = s.step(0, |ask| Some(Grant::local(ask.want))) {
        order.push(run.files[0].path);
        s.finish(run.id, End::Completed, [(run.files[0], Report::Accepted)]);
    }
    assert_eq!(order, [0, 1, 2, 3, 9, 4, 5]);
}

/// A named batch that follows another leaves the same turn.
#[test]
fn older_edits_have_their_turn_after_a_named_batch() {
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    let (w, origin) = older(0, Origin::Edit);
    s.enqueue(0, w, origin);
    let mut order = vec![];
    for i in 0..3 {
        s.enqueue(0, work(100 + i), Origin::Backlog);
        s.promote(0, &[work(100 + i).id], 1_000);
        let run = start(&mut s, 0);
        order.push(run.files[0].path);
        s.finish(run.id, End::Completed, [(run.files[0], Report::Accepted)]);
    }
    assert_eq!(order, [100, 0, 101]);
}

/// A file that an edit made now reaches only far off is catch-up, before the
/// catch-up from before the start, also before what failed there.
#[test]
fn catch_up_of_a_new_edit_comes_before_older_catch_up() {
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    let (w, origin) = older(0, Origin::CatchUp);
    s.enqueue(0, w, origin);
    s.enqueue(0, work(1), Origin::EditCatchUp);
    let first = start(&mut s, 120_000);
    assert_eq!(first.files, [work(1).id]);
}

/// Each edit adds catch-up of its own. It has the first turn, the older
/// catch-up the next one, so neither waits for the other to end.
#[test]
fn older_catch_up_shares_the_turns_with_that_of_new_edits() {
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    // Its lane waits for no quiet.
    let light = |mut w: Work| {
        w.slot = Some(1);
        w
    };
    for i in 0..2 {
        let (w, origin) = older(i, Origin::CatchUp);
        s.enqueue(0, light(w), origin);
    }
    let mut order = vec![];
    for i in 0..20 {
        s.enqueue(0, light(work(100 + i)), Origin::Edit);
        s.enqueue(0, light(work(200 + i)), Origin::EditCatchUp);
        let run = start(&mut s, 0);
        order.push(run.files[0].path);
        s.finish(run.id, End::Completed, [(run.files[0], Report::Accepted)]);
    }
    let turns: Vec<_> = order.into_iter().skip(4).step_by(5).collect();
    assert_eq!(turns, [200, 0, 201, 1]);
}

/// The same where free places of an edit's tier take what waits.
#[test]
fn older_catch_up_shares_the_free_places_with_that_of_new_edits() {
    let mut s = Scheduler::new(Policy::new(2, 2, None));
    for i in 0..2 {
        let (w, origin) = older(i, Origin::CatchUp);
        s.enqueue(0, w, origin);
    }
    let mut fill = vec![];
    for i in 0..4 {
        s.enqueue(0, work(100 + i), Origin::Edit);
        for n in 0..2 {
            s.enqueue(0, work(200 + 2 * i + n), Origin::EditCatchUp);
        }
        let run = start(&mut s, 0);
        assert_eq!((run.kind, run.files[0]), (Kind::Edit, work(100 + i).id));
        fill.push(run.files[1].path);
        let files = run.files.iter().map(|f| (*f, Report::Accepted));
        s.finish(run.id, End::Completed, files);
    }
    assert_eq!(fill, [200, 0, 201, 1]);
}

/// 032-574: a manual group's queued files cut each run of the older files, and
/// the next one, without an end.
#[test]
fn the_older_files_finish_in_one_run_beside_waiting_group_files() {
    let mut s = Scheduler::new(Policy::new(4, 32, None));
    s.configure_group(1, Group::slow(Moment::Manual, 1));
    for path in 0..32 {
        let id = FileId { project: 0, path };
        let mut w = Work::new(id, format!("k{path}"), 1, Lane(0));
        w.older = true;
        s.enqueue(0, w, Origin::CatchUp);
    }
    for path in 100..240 {
        let id = FileId { project: 0, path };
        let mut w = Work::new(id, format!("k{path}"), 1, Lane(0));
        (w.older, w.group) = (true, Some(1));
        s.enqueue(0, w, Origin::Edit);
    }
    let Step::Start(run) = s.step(0, |_| Some(Grant::local(4))) else {
        panic!("nothing starts")
    };
    assert_eq!((run.kind, run.files.len()), (Kind::Backlog, 32));
    for now in [1, 5_000, 28_000, 200_000] {
        assert!(matches!(s.step(now, |_| None), Step::Idle(_)), "at {now}");
    }
    let files = run.files.iter().map(|&id| (id, Report::Accepted));
    assert!(s.finish(run.id, End::Completed, files));
    assert!(s.queued().all(|w| w.group.is_some()));
}

/// 032-585: one that rests holds nothing, and comes back in its turn, not
/// before its time and not ahead of a newer edit.
#[test]
fn an_older_test_that_rests_comes_back_behind_newer_edits() {
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    for path in 0..2 {
        let (w, origin) = older(path, Origin::Edit);
        s.enqueue(0, w, origin);
    }
    for _ in 0..3 {
        let run = start(&mut s, 0);
        assert_eq!(run.files, [work(0).id]);
        s.finish(run.id, End::Completed, [(run.files[0], Report::Unstable)]);
    }
    assert!(s.rests(work(0).id));
    let mut fresh = 100;
    let mut order = |s: &mut Scheduler, now, n: u32| {
        (0..n)
            .map(|_| {
                fresh += 1;
                s.enqueue(now, work(fresh), Origin::Edit);
                let run = start(s, now);
                s.finish(run.id, End::Completed, [(run.files[0], Report::Accepted)]);
                run.files[0].path.min(100)
            })
            .collect::<Vec<_>>()
    };
    // The other one takes the turn, and then nothing older is left.
    let first = order(&mut s, 0, 10);
    assert_eq!(first.iter().filter(|&&f| f == 1).count(), 1);
    assert_eq!(first.iter().filter(|&&f| f == 0).count(), 0);
    assert_eq!(order(&mut s, 29_999, 10), [100; 10]);
    let back = order(&mut s, 30_000, 10);
    assert_ne!(back[0], 0);
    assert_eq!(back.iter().filter(|&&f| f == 0).count(), 1);
}
