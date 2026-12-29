//! 032-1076: an edit cuts a background run before its own files have new keys,
//! and runs that are cut again and again still come to an end.
use squeal_scheduler::*;

const LANE: Lane = Lane(0);

fn work(path: u32, revision: u64) -> Work {
    let id = FileId { project: 0, path };
    Work::new(id, format!("k{path}-{revision}"), revision, LANE)
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    match s.step(now, |ask| Some(Grant::local(ask.want))) {
        Step::Start(tier) => tier,
        other => panic!("expected a tier at {now}, got {other:?}"),
    }
}
fn complete(s: &mut Scheduler, t: &Tier) {
    let files = t.files.iter().map(|&id| (id, Report::Accepted));
    assert!(s.finish(t.id, End::Completed, files));
}
fn scheduler(files: u32) -> Scheduler {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    for n in 0..files {
        s.enqueue(0, work(n, 1), Origin::Backlog);
    }
    s
}

#[test]
fn an_edit_cuts_the_background_run_before_anything_is_queued() {
    let mut s = scheduler(3);
    let run = start(&mut s, 0);
    assert_eq!(run.kind, Kind::Backlog);
    assert!(!s.edit_comes(1, run.id, Lane(1)), "another lane");
    s.hold_until(Some(5));
    assert!(!s.edit_comes(1, run.id, LANE), "on hold");
    s.hold_until(None);
    assert!(s.edit_comes(1, run.id, LANE));
    assert!(!s.edit_comes(1, run.id, LANE), "only once");
    s.file_ended(1, run.id, work(0, 1).id);
    s.finish(run.id, End::Cancelled, [(work(0, 1).id, Report::Accepted)]);
    // Its result counts, and the others wait for a quiet moment as after any cut.
    assert_eq!(s.state(work(0, 1).id).unwrap().1, Phase::Settled);
    s.enqueue(2, work(9, 2), Origin::Edit);
    let edit = start(&mut s, 2);
    assert_eq!(edit.files, [work(9, 2).id]);
    assert!(!s.edit_comes(3, edit.id, LANE), "an edit's own run goes on");
    complete(&mut s, &edit);
    let idle = s.step(3, |ask| Some(Grant::local(ask.want)));
    assert!(matches!(idle, Step::Idle(Some(_))), "{idle:?}");
    assert_eq!(start(&mut s, 30_000).files.len(), 2);
}

#[test]
fn a_run_whose_files_have_all_ended_is_not_cut() {
    let mut s = scheduler(1);
    let run = start(&mut s, 0);
    s.file_ended(1, run.id, work(0, 1).id);
    assert!(!s.edit_comes(1, run.id, LANE));
}

/// One round of a background run whose own test writes a file that another one
/// reads. Whether the run could end that test. `early`: heard of at once.
fn round(s: &mut Scheduler, now: u64, revision: u64, early: bool) -> bool {
    let run = start(s, now);
    assert_eq!(run.kind, Kind::Backlog);
    s.note_revision(now + 1);
    let mut cut = early && s.edit_comes(now + 1, run.id, LANE);
    s.enqueue(now + 1, work(9, revision), Origin::Edit);
    cut |= matches!(s.step(now + 1, |_| None), Step::Cancel(..));
    if cut {
        s.finish(run.id, End::Cancelled, []);
    } else {
        complete(s, &run);
    }
    let edit = start(s, now + 2);
    assert_eq!(edit.files, [work(9, revision).id]);
    complete(s, &edit);
    !cut
}

#[test]
fn a_group_that_its_own_tests_cut_again_and_again_still_ends() {
    for early in [true, false] {
        let mut s = scheduler(2);
        let ended = (0..10).position(|n| round(&mut s, n * 60_000, n + 2, early));
        assert_eq!(ended, Some(3), "early {early}");
        assert!(s.queued().next().is_none());
    }
}

/// Somebody who edits also does so while nothing runs in the background.
#[test]
fn an_edit_in_between_starts_the_count_again() {
    let mut s = scheduler(2);
    for n in 0..10 {
        assert!(!round(&mut s, n * 60_000, n + 2, true), "round {n}");
        s.note_revision(n * 60_000 + 30_000);
    }
}

/// It spares a run until a file of it has ended, or until it hangs.
#[test]
fn a_spared_run_gives_way_after_its_first_file() {
    for hangs in [false, true] {
        let mut s = scheduler(2);
        for n in 0..3 {
            assert!(!round(&mut s, n * 60_000, n + 2, true));
        }
        let run = start(&mut s, 200_000);
        assert!(!s.edit_comes(200_001, run.id, LANE));
        let now = if hangs { 300_000 } else { 200_002 };
        if !hangs {
            s.file_ended(now, run.id, run.files[0]);
        }
        assert!(s.edit_comes(now, run.id, LANE), "hangs {hangs}");
    }
}

/// Three slow files that import the edited one directly, and three quick ones
/// that only reach it. A run takes three.
fn slow_and_quick() -> Scheduler {
    let mut s = Scheduler::new(Policy::new(1, 3, None));
    for n in 0..6 {
        s.enqueue(0, ranked(n, 1), Origin::CatchUp);
    }
    s
}
fn ranked(n: u32, revision: u64) -> Work {
    let mut work = work(n, revision);
    let slow = n < 3 && revision == 1;
    work.priority = if slow {
        Priority::Direct
    } else {
        Priority::Transitive
    };
    work.duration_ms = Some(if n < 3 { 40_000 } else { 100 });
    work
}
fn numbers(t: &Tier) -> Vec<u32> {
    let mut all: Vec<_> = t.files.iter().map(|id| id.path).collect();
    all.sort_unstable();
    all
}

#[test]
fn slow_files_whose_run_was_cut_let_the_others_run() {
    // An edit cuts it: early, with new keys for its files before the cut, or after it.
    for (early, moved) in [(true, false), (false, false), (true, true), (false, true)] {
        let what = format!("early {early}, moved {moved}");
        let mut s = slow_and_quick();
        let run = start(&mut s, 0);
        assert_eq!(numbers(&run), [0, 1, 2], "{what}");
        assert!(!early || s.edit_comes(1, run.id, LANE));
        if moved {
            for n in 0..3 {
                s.enqueue(1, ranked(n, 2), Origin::CatchUp);
            }
        }
        s.enqueue(1, work(9, 2), Origin::Edit);
        assert!(early || matches!(s.step(1, |_| None), Step::Cancel(..)));
        s.finish(run.id, End::Cancelled, []);
        let edit = start(&mut s, 2);
        complete(&mut s, &edit);
        let next = start(&mut s, 60_000);
        assert_eq!(numbers(&next), [3, 4, 5], "{what}");
        complete(&mut s, &next);
        assert_eq!(numbers(&start(&mut s, 60_001)), [0, 1, 2], "{what}");
    }
}

#[test]
fn a_front_place_comes_with_an_edit_and_only_a_run_uses_it_up() {
    let mut s = slow_and_quick();
    // The run did not begin, so the files had no turn.
    let run = start(&mut s, 0);
    s.finish(run.id, End::NotStarted, []);
    let run = start(&mut s, 1);
    assert_eq!(numbers(&run), [0, 1, 2]);
    // The next edit has a direct importer too.
    s.enqueue(2, work(9, 2), Origin::Edit);
    assert!(matches!(s.step(2, |_| None), Step::Cancel(..)));
    s.finish(run.id, End::Cancelled, []);
    let mut again = ranked(1, 3);
    again.priority = Priority::Direct;
    s.enqueue(2, again, Origin::CatchUp);
    let edit = start(&mut s, 2);
    complete(&mut s, &edit);
    let next = start(&mut s, 60_000);
    assert_eq!(next.files[0].path, 1);
    assert_eq!(numbers(&next), [1, 3, 4]);
}

fn refused(t: &Tier) -> impl Iterator<Item = (FileId, Report)> {
    t.files.iter().map(|&id| (id, Report::Unstable))
}

/// A test read a file that no key held yet, so its result is refused.
#[test]
fn a_refused_file_leads_the_next_run_unless_an_edit_cut_its_own() {
    // Its key moves before the run is closed, or with it.
    for (cut, moved) in [(false, false), (false, true), (true, false), (true, true)] {
        let what = format!("cut {cut}, moved {moved}");
        let mut s = slow_and_quick();
        let run = start(&mut s, 0);
        assert!(!cut || s.edit_comes(1, run.id, LANE));
        if moved {
            for n in 0..3 {
                s.enqueue(1, ranked(n, 2), Origin::Backlog);
            }
        }
        // A cut run can end by itself all the same.
        assert!(s.finish(run.id, End::Completed, refused(&run)));
        let next = start(&mut s, 60_000);
        let first = if cut { [3, 4, 5] } else { [0, 1, 2] };
        assert_eq!(numbers(&next), first, "{what}");
    }
}

#[test]
fn a_file_refused_again_and_again_rests_and_then_waits_behind() {
    let mut s = slow_and_quick();
    for now in 0..3 {
        let run = start(&mut s, now);
        assert_eq!(numbers(&run), [0, 1, 2], "{now}");
        assert!(s.finish(run.id, End::Completed, refused(&run)));
    }
    assert!((0..3).all(|n| s.rests(ranked(n, 1).id)));
    let run = start(&mut s, 3);
    assert_eq!(numbers(&run), [3, 4, 5]);
    complete(&mut s, &run);
    assert_eq!(s.step(4, |_| None), Step::Idle(Some(30_003)));
    for n in 3..6 {
        s.enqueue(5, ranked(n, 2), Origin::CatchUp);
    }
    assert_eq!(numbers(&start(&mut s, 60_000)), [3, 4, 5]);
}

#[test]
fn a_join_survives_requeue_but_not_withdrawal_or_replacement() {
    let mut s = scheduler(1);
    let id = work(0, 1).id;
    let run = start(&mut s, 0);
    s.await_result(id, "k0-1");
    assert!(s.edit_comes(1, run.id, LANE));
    assert!(s.finish(run.id, End::Cancelled, []));
    assert!(s.has_request());
    s.enqueue(2, work(0, 2), Origin::Edit);
    assert!(!s.has_request());
    s.await_result(id, "k0-2");
    assert!(s.has_request());
    s.forget(id);
    s.enqueue(3, work(0, 2), Origin::Backlog);
    assert!(!s.has_request());
    s.await_result(id, "k0-2");
    assert!(s.cached(work(0, 2)));
    assert!(!s.has_request());
}
