//! 032-760. Somebody waits for the result of an edited test until it is told.
//! Meanwhile its key can move by itself, its run can be refused or lost, and
//! the settings or the runner can change. None of that makes it backlog.
use squeal_scheduler::*;

const EDITED: FileId = FileId {
    project: 0,
    path: 0,
};

fn work(path: u32, version: u64) -> Work {
    let id = FileId { project: 0, path };
    Work::new(id, format!("k{path}-{version}"), version, Lane(0))
}
fn new() -> Scheduler {
    Scheduler::new(Policy::new(1, 10, None))
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    let Step::Start(t) = s.step(now, |ask| Some(Grant::local(ask.want))) else {
        panic!("expected a tier at {now}")
    };
    t
}
/// The edited file runs, and has been refused `before` times.
fn runs(origin: Origin, before: u64) -> (Scheduler, Tier) {
    let mut s = new();
    s.enqueue(0, work(0, 1), origin);
    for now in 0..before {
        let t = start(&mut s, now);
        assert!(s.finish(t.id, End::Completed, [(EDITED, Report::Unstable)]));
    }
    let t = start(&mut s, before);
    assert_eq!(t.files, [EDITED]);
    (s, t)
}
/// What starts first at `now`, when much else is queued.
fn first(s: &mut Scheduler, now: u64) -> (Kind, bool) {
    for n in 1..300 {
        s.enqueue(now, work(n, 1), Origin::Backlog);
    }
    let t = start(s, now);
    (t.kind, t.files.contains(&EDITED))
}
const AT_ONCE: (Kind, bool) = (Kind::Edit, true);

#[test]
fn it_goes_first_after_a_rest_whenever_its_key_moved() {
    // While it rests, during its last run before that, and in both.
    for (during, after) in [(false, true), (true, false), (true, true)] {
        let what = format!("during {during}, after {after}");
        let (mut s, t) = runs(Origin::Edit, 2);
        if during {
            s.enqueue(3, work(0, 2), Origin::Backlog);
        }
        assert!(s.finish(t.id, End::Completed, [(EDITED, Report::Unstable)]));
        assert!(s.rests(EDITED), "{what}");
        assert_eq!(s.step(4, |_| None), Step::Idle(Some(30_004)), "{what}");
        if after {
            s.enqueue(5, work(0, 3), Origin::Backlog);
        }
        assert_eq!(first(&mut s, 40_000), AT_ONCE, "{what}");
    }
}

#[test]
fn it_goes_first_after_a_run_without_a_result() {
    for (end, reports) in [
        (End::Completed, vec![(EDITED, Report::Unknown)]),
        (End::TimedOut, vec![]),
    ] {
        // Its key moves, or somebody asks for it at the same one.
        for version in [2, 1] {
            let (mut s, t) = runs(Origin::Edit, 0);
            assert!(s.finish(t.id, end, reports.clone()));
            assert_eq!(s.state(EDITED).unwrap().1, Phase::Unknown);
            s.enqueue(3, work(0, version), Origin::Backlog);
            assert_eq!(first(&mut s, 3), AT_ONCE, "{end:?}, {version}");
        }
    }
}

#[test]
fn it_goes_first_under_new_settings() {
    let (mut old, t) = runs(Origin::Edit, 2);
    let mut s = new();
    s.number_after(&old);
    s.enqueue(3, work(0, 1), Origin::Backlog);
    assert_eq!(first(&mut s, 3), AT_ONCE, "it ran");

    assert!(old.finish(t.id, End::Completed, [(EDITED, Report::Unstable)]));
    let mut again = new();
    again.number_after(&old);
    // The settings change once more, before anything was queued.
    let mut s = new();
    s.number_after(&again);
    s.enqueue(3, work(0, 2), Origin::Backlog);
    assert_eq!(first(&mut s, 3), AT_ONCE, "it rested");
}

#[test]
fn it_goes_first_when_its_runner_lists_it_again() {
    let mut s = new();
    s.enqueue(0, work(0, 1), Origin::Edit);
    s.unlist(EDITED);
    assert!(s.state(EDITED).is_none());
    assert!(s.waits_unlisted(EDITED));
    s.enqueue(3, work(0, 1), Origin::Backlog);
    assert!(!s.waits_unlisted(EDITED));
    assert_eq!(first(&mut s, 3), AT_ONCE);

    // Nobody waits for a file that is gone, or for one in the background.
    let mut s = new();
    s.enqueue(0, work(0, 1), Origin::Edit);
    s.unlist(EDITED);
    s.forget(EDITED);
    assert!(!s.waits_unlisted(EDITED));
    s.enqueue(0, work(0, 1), Origin::Backlog);
    s.unlist(EDITED);
    assert!(!s.waits_unlisted(EDITED));
}

#[test]
fn it_keeps_its_place_among_other_edits() {
    // Its run is overtaken, or lost, by a move of its key.
    for lost in [false, true] {
        let mut s = new();
        let mut edited = work(0, 1);
        edited.priority = Priority::Edited;
        s.enqueue(0, edited, Origin::Edit);
        let t = start(&mut s, 0);
        let mut other = work(1, 1);
        other.priority = Priority::Direct;
        s.enqueue(1, other, Origin::Edit);
        if lost {
            assert!(s.finish(t.id, End::Completed, [(EDITED, Report::Unknown)]));
            s.enqueue(2, work(0, 2), Origin::Backlog);
        } else {
            s.enqueue(2, work(0, 2), Origin::Backlog);
            assert!(s.finish(t.id, End::Completed, []));
        }
        assert_eq!(start(&mut s, 3).files, [EDITED], "lost {lost}");
    }
    // One from before the start stays behind an edit that is made now.
    let mut s = new();
    let mut older = work(0, 1);
    older.older = true;
    older.priority = Priority::Edited;
    s.enqueue(0, older, Origin::Edit);
    s.enqueue(1, work(0, 2), Origin::Backlog);
    s.enqueue(2, work(1, 1), Origin::Edit);
    assert_eq!(start(&mut s, 3).files, [work(1, 1).id]);
}

#[test]
fn catch_up_stays_catch_up_and_a_told_result_is_the_end() {
    let mut s = new();
    s.enqueue(0, work(0, 1), Origin::CatchUp);
    let t = start(&mut s, 0);
    assert!(s.finish(t.id, End::Completed, [(EDITED, Report::Unknown)]));
    for n in 2..300 {
        s.enqueue(1, work(n, 1), Origin::Backlog);
    }
    s.enqueue(1, work(0, 2), Origin::Backlog);
    // Behind an edit, before what was never edited.
    s.enqueue(1, work(1, 1), Origin::Edit);
    let edit = start(&mut s, 1);
    assert_eq!(edit.files, [work(1, 1).id]);
    assert!(s.finish(edit.id, End::Completed, [(edit.files[0], Report::Accepted)]));
    assert_eq!(start(&mut s, 2).files[0], EDITED);

    let (mut s, t) = runs(Origin::Edit, 0);
    assert!(s.finish(t.id, End::Completed, [(EDITED, Report::Accepted)]));
    s.enqueue(1, work(0, 2), Origin::Backlog);
    s.unlist(EDITED);
    assert!(!s.waits_unlisted(EDITED));
    s.enqueue(1, work(0, 2), Origin::Backlog);
    assert_eq!(first(&mut s, 1).0, Kind::Backlog);
}
