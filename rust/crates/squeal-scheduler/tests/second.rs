//! 032-904: a run that only looks again at a new failure.
use squeal_scheduler::*;

fn work(path: u32) -> Work {
    Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0))
}
fn look(path: u32) -> Work {
    let mut w = work(path);
    (w.forced, w.second) = (true, true);
    w
}
fn step(s: &mut Scheduler, now: u64) -> Step {
    s.step(now, |ask| Some(Grant::local(ask.want)))
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    let Step::Start(t) = step(s, now) else {
        panic!("expected a tier")
    };
    t
}
/// File 0 has run and is looked at again.
fn owed() -> Scheduler {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    s.enqueue(0, work(0), Origin::Edit);
    let t = start(&mut s, 0);
    assert!(s.finish(t.id, End::Completed, [(work(0).id, Report::Accepted)]));
    assert!(!s.looks_again(work(0).id));
    s.enqueue(1, look(0), Origin::Backlog);
    assert!(s.looks_again(work(0).id));
    s
}
/// Whether file 0 looks again, and whether its next run is forced.
fn state(s: &Scheduler) -> (bool, bool) {
    let id = work(0).id;
    (s.looks_again(id), s.state(id).unwrap().0.forced)
}

#[test]
fn it_ends_with_its_result() {
    let mut s = owed();
    let t = start(&mut s, 1);
    assert!(s.selected(t.id, work(0).id).unwrap().second);
    assert_eq!(state(&s), (true, true));
    assert!(s.finish(t.id, End::Completed, [(work(0).id, Report::Accepted)]));
    assert!(!s.looks_again(work(0).id));
    assert_eq!(step(&mut s, 2), Step::Idle(None));
}

#[test]
fn a_listing_with_the_same_key_leaves_it_and_a_new_key_ends_it() {
    for running in [false, true] {
        let mut s = owed();
        if running {
            start(&mut s, 1);
        }
        let mut same = work(0);
        same.revision = 2;
        s.enqueue(2, same, Origin::Backlog);
        assert_eq!(state(&s), (true, true), "running {running}");
        let mut moved = work(0);
        (moved.key, moved.revision) = ("new".into(), 3);
        s.enqueue(3, moved, Origin::Edit);
        assert_eq!(state(&s), (false, false), "running {running}");
    }
}

/// Someone waits for this run, so it is no second look any more.
#[test]
fn a_run_that_somebody_asks_for_replaces_it() {
    for running in [false, true] {
        let mut s = owed();
        if running {
            start(&mut s, 1);
        }
        let mut asked = work(0);
        (asked.revision, asked.forced) = (2, true);
        s.enqueue(2, asked, Origin::Backlog);
        assert_eq!(state(&s), (false, true), "running {running}");
    }
}

#[test]
fn an_edit_that_cancels_it_leaves_it_owed() {
    let mut s = owed();
    let t = start(&mut s, 1);
    s.enqueue(2, work(1), Origin::Edit);
    assert!(matches!(step(&mut s, 2), Step::Cancel(id, _) if id == t.id));
    assert!(s.finish(t.id, End::Cancelled, []));
    assert_eq!(state(&s), (true, true));
    // The edited file goes first.
    assert_eq!(start(&mut s, 3).files, [work(1).id, work(0).id]);
    assert_eq!(state(&s), (true, true));
}
