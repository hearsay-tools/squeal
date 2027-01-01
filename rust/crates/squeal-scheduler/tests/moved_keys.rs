//! 032-760. The key of a file can move although nobody edited anything: its
//! run read a file that no key held yet, or another run wrote into a folder
//! that it lists. The caller queues such a file as backlog.
use squeal_scheduler::*;

fn work(path: u32, version: u64) -> Work {
    let id = FileId { project: 0, path };
    Work::new(id, format!("k{path}-{version}"), version, Lane(0))
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    let Step::Start(t) = s.step(now, |ask| Some(Grant::local(ask.want))) else {
        panic!("expected a tier")
    };
    t
}
fn cut(s: &mut Scheduler, now: u64) -> Option<Cancel> {
    match s.step(now, |_| None) {
        Step::Cancel(_, cause) => Some(cause),
        _ => None,
    }
}
/// A run of three files that nobody waits for.
fn running(origin: Origin) -> (Scheduler, Tier) {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    for n in 0..3 {
        s.enqueue(0, work(n, 1), origin);
    }
    let t = start(&mut s, 0);
    assert_eq!((t.kind, t.files.len()), (Kind::Backlog, 3));
    (s, t)
}

#[test]
fn a_key_that_moved_without_an_edit_cuts_no_run() {
    for origin in [Origin::Backlog, Origin::CatchUp] {
        for moved in 1..=3 {
            let what = format!("{origin:?}, {moved} moved");
            let (mut s, t) = running(origin);
            for version in [2, 3] {
                for n in 0..moved {
                    s.enqueue(1, work(n, version), Origin::Backlog);
                }
                for now in [1, 30_000, 200_000] {
                    assert_eq!(cut(&mut s, now), None, "{what}, at {now}");
                }
            }
            // Its files are not lost: the next run has them, and no wait holds it.
            let rest = (moved..3).map(|n| (work(n, 1).id, Report::Accepted));
            assert!(s.finish(t.id, End::Completed, rest));
            let next = start(&mut s, 200_001);
            let ids: Vec<_> = (0..moved).map(|n| work(n, 1).id).collect();
            assert_eq!((next.kind, next.files), (Kind::Backlog, ids), "{what}");
            assert_eq!(s.running().count(), 1);
        }
    }
}

#[test]
fn an_edit_of_a_file_that_runs_cuts_it_also_after_such_a_move() {
    for origin in [Origin::Edit, Origin::EditCatchUp, Origin::CatchUp] {
        for own in [false, true] {
            let (mut s, _) = running(Origin::Backlog);
            if own {
                s.enqueue(1, work(0, 2), Origin::Backlog);
                assert_eq!(cut(&mut s, 1), None);
            }
            s.enqueue(2, work(0, 3), origin);
            // What moved again meanwhile is still the work of that edit.
            s.enqueue(2, work(0, 4), Origin::Backlog);
            assert_eq!(cut(&mut s, 2), Some(Cancel::Backlog), "{origin:?} {own}");
        }
    }
}

#[test]
fn a_file_that_is_gone_or_an_edit_elsewhere_cuts_as_before() {
    let (mut s, _) = running(Origin::Backlog);
    s.forget(work(0, 1).id);
    assert_eq!(cut(&mut s, 1), Some(Cancel::Backlog));

    let (mut s, _) = running(Origin::Backlog);
    for n in 0..3 {
        s.enqueue(1, work(n, 2), Origin::Backlog);
    }
    s.enqueue(1, work(9, 2), Origin::Edit);
    assert_eq!(cut(&mut s, 1), Some(Cancel::Backlog));
}

/// The run of an edit is overtaken by what it read: somebody waits for that.
#[test]
fn an_edit_stays_an_edit_when_its_key_moves() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    for n in 0..5 {
        s.enqueue(0, work(n + 10, 1), Origin::Backlog);
    }
    s.enqueue(0, work(0, 1), Origin::Edit);
    let t = start(&mut s, 0);
    s.enqueue(1, work(0, 2), Origin::Backlog);
    assert!(s.finish(t.id, End::Completed, []));
    let next = start(&mut s, 2);
    assert_eq!((next.kind, next.files), (Kind::Edit, vec![work(0, 1).id]));
}

/// A wait for quiet is about edits. A test that writes into a folder that
/// another one lists would extend it again and again.
#[test]
fn such_a_move_makes_no_wait_longer() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, work(0, 1), Origin::EditCatchUp);
    for (now, version) in [(60_000, 2), (119_000, 3)] {
        s.enqueue(now, work(0, version), Origin::Backlog);
        assert!(matches!(s.step(now, |_| None), Step::Idle(Some(120_000))));
    }
    assert_eq!(start(&mut s, 120_000).files, [work(0, 1).id]);

    let (mut s, t) = running(Origin::Backlog);
    s.enqueue(1, work(9, 1), Origin::Edit);
    assert_eq!(cut(&mut s, 1), Some(Cancel::Backlog));
    assert!(s.finish(t.id, End::Cancelled, []));
    let edit = start(&mut s, 2);
    assert!(s.finish(edit.id, End::Completed, [(work(9, 1).id, Report::Accepted)]));
    s.enqueue(15_000, work(0, 2), Origin::Backlog);
    assert_eq!(start(&mut s, 20_001).kind, Kind::Backlog);
}

/// 032-1318. What the run may have written itself moved the key.
fn by_run(path: u32, version: u64) -> Work {
    Work {
        by_run: true,
        ..work(path, version)
    }
}

#[test]
fn what_a_run_may_have_written_itself_does_not_end_it() {
    for origin in [Origin::Edit, Origin::Backlog] {
        let mut s = Scheduler::new(Policy::new(1, 10, None));
        s.enqueue(0, work(0, 1), origin);
        let t = start(&mut s, 0);
        for version in [2, 3] {
            s.enqueue(1, by_run(0, version), Origin::Backlog);
            for now in [1, 30_000, 200_000] {
                assert_eq!(cut(&mut s, now), None, "{origin:?} {version}");
            }
            // It is queued at the new key, and its run goes on (032-1333).
            let id = work(0, 1).id;
            let (_, phase) = s.state(id).unwrap();
            let shown = s.shown(id, phase);
            assert_eq!((phase, shown), (Phase::Queued, Phase::Running(t.id)));
        }
        // It runs again at the key that it has now.
        assert!(s.finish(t.id, End::Completed, [(work(0, 1).id, Report::Unknown)]));
        let id = work(0, 1).id;
        assert_eq!(s.shown(id, Phase::Queued), Phase::Queued);
        let next = start(&mut s, 200_001);
        assert_eq!(next.files, [id]);
        // What was so for one run says nothing of the next one.
        s.enqueue(200_002, work(0, 4), Origin::Edit);
        assert!(cut(&mut s, 200_002).is_some(), "{origin:?}");
    }
}

#[test]
fn an_edit_ends_it_whatever_its_own_writes_moved_before_or_after() {
    for origin in [Origin::Edit, Origin::Backlog] {
        for (before, after) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut s = Scheduler::new(Policy::new(1, 10, None));
            s.enqueue(0, work(0, 1), origin);
            start(&mut s, 0);
            if before {
                s.enqueue(1, by_run(0, 2), Origin::Backlog);
                assert_eq!(cut(&mut s, 1), None);
            }
            s.enqueue(2, work(0, 3), Origin::Edit);
            if after {
                s.enqueue(2, by_run(0, 4), Origin::Backlog);
            }
            assert!(cut(&mut s, 2).is_some(), "{origin:?} {before} {after}");
            assert_eq!(s.shown(work(0, 1).id, Phase::Queued), Phase::Queued);
        }
    }
}

/// 032-1333. Somebody else writes an ignored file that the test read, and it
/// does so again and again. The run goes on, and is shown to the end.
#[test]
fn a_run_is_shown_to_its_end_also_when_its_file_rests() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let id = work(0, 1).id;
    let shown = |s: &Scheduler| s.shown(id, s.state(id).unwrap().1);
    s.enqueue(0, work(0, 1), Origin::Backlog);
    let mut rested = false;
    for version in 2..6 {
        // Past each rest, which begins with a step.
        let now = version * 200_000;
        cut(&mut s, now - 100_000);
        let t = start(&mut s, now);
        s.enqueue(now + 1, work(0, version), Origin::Backlog);
        assert_eq!(cut(&mut s, now + 1), None);
        rested |= s.resting().count() == 1;
        assert_eq!(shown(&s), Phase::Running(t.id), "{version}");
        let all: Vec<_> = s.shown_unfinished().map(|(w, p)| (w.id, p)).collect();
        assert_eq!(all, [(id, Phase::Running(t.id))]);
        assert!(s.finish(t.id, End::Completed, [(id, Report::Unknown)]));
        assert_eq!(shown(&s), s.state(id).unwrap().1);
    }
    assert!(rested);
}

/// Somebody asked for a run of its own at the key that runs (032-1333): that one
/// has not begun, and whoever asks next can join it.
#[test]
fn a_run_asked_beside_an_open_one_is_shown_as_queued() {
    for second in [false, true] {
        let mut s = Scheduler::new(Policy::new(1, 10, None));
        let id = work(0, 1).id;
        let open = Work {
            second,
            ..work(0, 1)
        };
        s.enqueue(0, open, Origin::Backlog);
        let t = start(&mut s, 0);
        let asked = Work {
            forced: true,
            ..work(0, 1)
        };
        s.enqueue(1, asked, Origin::Backlog);
        assert_eq!(s.state(id).unwrap().1, Phase::Queued);
        assert_eq!(s.shown(id, Phase::Queued), Phase::Queued, "{second}");
        // Its key moves, and the open run is an old one again.
        s.enqueue(2, work(0, 2), Origin::Backlog);
        assert_eq!(s.shown(id, Phase::Queued), Phase::Running(t.id));
    }
}

/// Its file has ended, and another file of the same run has not. The result comes
/// with the end of the run, so until then nobody is told to run it (032-1333).
#[test]
fn a_file_that_ended_is_shown_as_running_until_its_run_has_ended() {
    for moved_first in [false, true] {
        let (mut s, t) = running(Origin::Backlog);
        let id = work(0, 1).id;
        let shown = |s: &Scheduler| s.shown(id, s.state(id).unwrap().1);
        if moved_first {
            s.enqueue(1, by_run(0, 2), Origin::Backlog);
        }
        assert!(s.file_ended(2, t.id, id));
        if !moved_first {
            // Without a move this is so anyway.
            assert_eq!(shown(&s), Phase::Running(t.id));
            s.enqueue(3, by_run(0, 2), Origin::Backlog);
        }
        assert_eq!(shown(&s), Phase::Running(t.id), "{moved_first}");
        let all = t.files.iter().map(|&id| (id, Report::Unknown));
        assert!(s.finish(t.id, End::Completed, all));
        assert_eq!(shown(&s), Phase::Queued);
    }
}

/// `shown` is for readers. What a file is owed does not change by it: one more run
/// for whoever asks after the file has ended, and not two (032-1333).
#[test]
fn a_file_asked_for_after_it_ended_runs_once_more() {
    for moved_first in [false, true] {
        for (asks, forced) in [(0, false), (1, false), (2, false), (1, true), (2, true)] {
            let what = format!("{moved_first} {asks} {forced}");
            let (mut s, t) = running(Origin::Backlog);
            let id = work(0, 1).id;
            let mut steps = [true, false];
            if !moved_first {
                steps.reverse();
            }
            for moves in steps {
                match moves {
                    true => _ = s.enqueue(1, by_run(0, 2), Origin::Backlog),
                    false => assert!(s.file_ended(1, t.id, id)),
                }
            }
            for _ in 0..asks {
                if forced {
                    let asked = Work {
                        forced: true,
                        ..work(0, 2)
                    };
                    s.enqueue(2, asked, Origin::Backlog);
                }
                assert!(s.request(id, &work(0, 2).key), "{what}");
            }
            assert_eq!(s.shown(id, Phase::Queued), Phase::Running(t.id), "{what}");
            let others = (1..3).map(|n| (work(n, 1).id, Report::Accepted));
            let all = others.chain([(id, Report::Unknown)]);
            assert!(s.finish(t.id, End::Completed, all));
            let next = start(&mut s, 200_001);
            assert_eq!(next.files, [id], "{what}");
            assert!(s.finish(next.id, End::Completed, [(id, Report::Accepted)]));
            assert_eq!(s.state(id).unwrap().1, Phase::Settled, "{what}");
            let idle = s.step(900_000, |ask| Some(Grant::local(ask.want)));
            assert!(matches!(idle, Step::Idle(_)), "{what}: {idle:?}");
        }
    }
}

/// A run that is cut or dies after the file has ended tells nothing of it.
#[test]
fn a_run_that_is_cut_or_dies_is_not_shown_for_a_file_that_ended() {
    let id = work(0, 1).id;
    let begun = || {
        let (mut s, t) = running(Origin::Backlog);
        s.enqueue(1, by_run(0, 2), Origin::Backlog);
        assert!(s.file_ended(1, t.id, id));
        assert_eq!(s.shown(id, Phase::Queued), Phase::Running(t.id));
        (s, t)
    };
    let shown = |s: &Scheduler| s.shown(id, s.state(id).unwrap().1);
    let (mut s, t) = begun();
    s.enqueue(2, work(9, 1), Origin::Edit);
    assert_eq!(cut(&mut s, 2), Some(Cancel::Backlog));
    // From the cut on, not only from the end of the run.
    assert_eq!(shown(&s), Phase::Queued);
    assert!(s.finish(t.id, End::Cancelled, []));
    assert_eq!(shown(&s), Phase::Queued);
    for end in [End::Cancelled, End::Returned, End::TimedOut, End::Lost] {
        let (mut s, t) = begun();
        assert!(s.finish(t.id, end, []));
        assert_eq!(shown(&s), Phase::Queued, "{end:?}");
        assert_eq!(s.running().count(), 0);
    }
}
