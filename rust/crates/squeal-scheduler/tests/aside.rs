//! 032-696: the queue of the files that wait beside a first part.
use squeal_scheduler::*;

fn file(path: u32) -> Work {
    Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0))
}
fn step(s: &mut Scheduler, now: u64) -> Step {
    s.step(now, |ask| Some(Grant::local(ask.want)))
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    match step(s, now) {
        Step::Start(t) => t,
        other => panic!("expected a tier: {other:?}"),
    }
}
fn paths(t: &Tier) -> Vec<u32> {
    t.files.iter().map(|f| f.path).collect()
}
fn queued(s: &Scheduler) -> Vec<u32> {
    s.queued().map(|w| w.id.path).collect()
}

#[test]
fn only_what_stays_runs_and_the_rest_keeps_its_place() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    for n in 0..4 {
        s.enqueue(0, file(n), Origin::Edit);
    }
    // Somebody waits for the last one, so it is the next.
    s.promote(0, &[file(3).id], 1000);
    let aside = s.set_aside(|id| id.path == 1);
    assert_eq!(
        aside.owed().map(|w| w.id.path).collect::<Vec<_>>(),
        [0, 2, 3]
    );
    let t = start(&mut s, 1);
    assert_eq!(paths(&t), [1]);
    s.finish(t.id, End::Completed, [(t.files[0], Report::Accepted)]);
    assert!(matches!(step(&mut s, 2), Step::Idle(_)));
    s.take_back(aside);
    assert_eq!(queued(&s), [0, 2, 3]);
    assert_eq!(paths(&start(&mut s, 3)), [3]);
}

#[test]
fn what_was_decided_meanwhile_stays_and_is_still_the_edits() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let edit = Work {
        priority: Priority::Edited,
        ..file(1)
    };
    s.enqueue(0, edit, Origin::Edit);
    let aside = s.set_aside(|_| false);
    assert!(s.state(file(1).id).is_none());
    let new = Work {
        key: "new".into(),
        ..file(1)
    };
    s.enqueue(1, new, Origin::Backlog);
    s.take_back(aside);
    let work = s.state(file(1).id).unwrap().0;
    assert_eq!((&*work.key, work.priority), ("new", Priority::Edited));
    assert_eq!(s.origin(file(1).id), Origin::Edit);

    // One that has its result owes nothing.
    let aside = s.set_aside(|_| false);
    s.cached(Work {
        key: "last".into(),
        ..file(1)
    });
    s.take_back(aside);
    assert_eq!(s.state(file(1).id).unwrap().1, Phase::Settled);
}

/// Its run began for a listing that is no more, and its edit still waits.
#[test]
fn a_file_with_an_open_run_waits_with_its_origin_and_rank() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let edit = Work {
        priority: Priority::Edited,
        ..file(0)
    };
    s.enqueue(0, edit, Origin::Edit);
    let run = start(&mut s, 0);
    s.enqueue(0, file(1), Origin::Edit);
    let aside = s.set_aside(|id| id.path == 1);
    assert!(s.state(file(0).id).is_none());
    assert_eq!(aside.owed().count(), 1);
    s.finish(run.id, End::Completed, [(run.files[0], Report::Accepted)]);
    let first = start(&mut s, 1);
    assert_eq!(paths(&first), [1]);
    s.finish(
        first.id,
        End::Completed,
        [(first.files[0], Report::Accepted)],
    );
    s.take_back(aside);
    let moved = Work {
        key: "moved".into(),
        ..file(0)
    };
    s.enqueue(2, moved, Origin::Backlog);
    let (work, phase) = s.state(file(0).id).unwrap();
    assert_eq!((work.priority, phase), (Priority::Edited, Phase::Queued));
    assert_eq!(start(&mut s, 2).kind, Kind::Edit);
}

#[test]
fn a_file_that_rests_still_rests() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, file(0), Origin::Edit);
    while !s.rests(file(0).id) {
        let t = start(&mut s, 0);
        s.finish(t.id, End::Completed, [(t.files[0], Report::Unstable)]);
    }
    let Step::Idle(Some(end)) = step(&mut s, 0) else {
        panic!("no end")
    };
    let aside = s.set_aside(|_| false);
    assert_eq!(aside.owed().count(), 1);
    assert_eq!(step(&mut s, 1), Step::Idle(None));
    s.take_back(aside);
    assert!(s.rests(file(0).id));
    assert_eq!(step(&mut s, 1), Step::Idle(Some(end)));
    assert_eq!(paths(&start(&mut s, end)), [0]);
}

/// A slow group may be put off for 50 ms. A first part is no new budget.
#[test]
fn a_group_that_was_put_off_is_not_put_off_anew() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    s.configure_group(
        1,
        Group {
            max_defer_ms: Some(50),
            ..Group::slow(Moment::Edit { quiet_ms: 0 }, 2)
        },
    );
    s.set_overloaded(1, true);
    let slow = Work {
        group: Some(1),
        lane: Lane(1),
        ..file(0)
    };
    s.enqueue(0, slow, Origin::Edit);
    assert_eq!(step(&mut s, 0), Step::Idle(Some(50)));
    assert_eq!(step(&mut s, 40), Step::Idle(Some(50)));
    let aside = s.set_aside(|_| false);
    assert_eq!(step(&mut s, 41), Step::Idle(None));
    s.take_back(aside);
    assert_eq!(step(&mut s, 45), Step::Idle(Some(55)));
    assert_eq!(paths(&start(&mut s, 55)), [0]);
}

/// A run that has ended and that a first part cannot judge.
#[test]
fn a_run_that_waits_aside_holds_no_lane_and_keeps_its_files() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    for n in 0..3 {
        s.enqueue(0, file(n), Origin::Backlog);
    }
    let run = start(&mut s, 0);
    assert_eq!(paths(&run), [0, 1, 2]);
    s.enqueue(1, file(9), Origin::Edit);
    assert_eq!(step(&mut s, 1), Step::Cancel(run.id, Cancel::Backlog));
    s.wait_aside(run.id);
    let aside = s.set_aside(|id| [1, 9].contains(&id.path));
    // One of its files is in the first part and runs there again.
    assert_eq!(queued(&s), [1, 9]);
    let edit = start(&mut s, 2);
    assert_eq!(paths(&edit), [9]);
    s.finish(edit.id, End::Completed, [(file(9).id, Report::Accepted)]);
    assert!(s.selected(run.id, file(0).id).is_some());
    s.take_back(aside);
    assert_eq!(queued(&s), [1]);
    let done = [0, 1].map(|n| (file(n).id, Report::Accepted));
    assert!(s.finish(run.id, End::Cancelled, done));
    let phase = |n: u32| s.state(file(n).id).unwrap().1;
    assert_eq!(
        [0, 1, 2].map(phase),
        [Phase::Settled, Phase::Queued, Phase::Queued]
    );
}

#[test]
fn a_run_that_is_lost_while_it_waits_leaves_no_file_behind() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, file(0), Origin::Backlog);
    let run = start(&mut s, 0);
    s.wait_aside(run.id);
    let aside = s.set_aside(|_| false);
    assert!(s.finish(run.id, End::Cancelled, []));
    s.take_back(aside);
    assert_eq!(queued(&s), [0]);
}

/// A file waited beside a first part, and the listing of the rest found that it
/// failed in another worktree (032-1085). For that it takes no place in an
/// edit's run. An edit of the file or of an import is another matter.
#[test]
fn an_edit_runs_what_waited_beside_a_first_part_in_its_own_run() {
    for by in [None, Some(Priority::Edited), Some(Priority::Transitive)] {
        let mut s = Scheduler::new(Policy::new(3, 10, None));
        s.enqueue(0, file(1), Origin::Backlog);
        s.enqueue(0, file(2), Origin::Backlog);
        let aside = s.set_aside(|_| false);
        s.take_back(aside);
        for n in [1, 2] {
            s.enqueue(1, file(n), Origin::Backlog);
            s.left_waiting(file(n).id);
        }
        let edited = |n: u32, priority| Work {
            key: "new".into(),
            revision: 2,
            edited: true,
            priority,
            ..file(n)
        };
        s.enqueue(2, edited(3, Priority::Edited), Origin::Edit);
        if let Some(priority) = by {
            s.enqueue(2, edited(1, priority), Origin::Edit);
        }
        let mut first = paths(&start(&mut s, 3));
        first.sort_unstable();
        let expected: &[u32] = if by.is_some() { &[1, 3] } else { &[3] };
        assert_eq!(first, expected, "{by:?}");
        // The other one is not lost.
        assert!(queued(&s).contains(&2));
    }
}
