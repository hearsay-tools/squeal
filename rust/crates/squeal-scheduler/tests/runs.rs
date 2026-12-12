use squeal_scheduler::*;

fn work(path: u32) -> Work {
    Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0))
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
fn complete(s: &mut Scheduler, t: &Tier) {
    let files = t.files.iter().map(|&id| (id, Report::Accepted));
    assert!(s.finish(t.id, End::Completed, files));
}
fn phase(s: &Scheduler, path: u32) -> Phase {
    s.state(work(path).id).unwrap().1
}

#[test]
fn superseded_even_if_reverted_and_late_duplicate_cannot_take_the_lane() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    s.enqueue(0, work(0), Origin::Edit);
    let first = start(&mut s, 0);
    let mut w = work(0);
    w.revision = 2;
    w.key = "b".into();
    s.enqueue(1, w, Origin::Edit);
    s.enqueue(
        2,
        Work {
            revision: 3,
            ..work(0)
        },
        Origin::Edit,
    );
    assert_eq!(step(&mut s, 2), Step::Cancel(first.id, Cancel::Superseded));
    assert_eq!(step(&mut s, 2), Step::Idle(None));
    complete(&mut s, &first);
    let next = start(&mut s, 3);
    assert!(!s.finish(first.id, End::Lost, []));
    assert_eq!(phase(&s, 0), Phase::Running(next.id));
    complete(&mut s, &next);
    s.enqueue(4, work(0), Origin::Edit);
    assert_eq!(phase(&s, 0), Phase::Settled);
}

#[test]
fn partial_timeout_splits_only_incomplete_files_keeps_force_and_stops_at_one() {
    let mut s = Scheduler::new(Policy::new(5, 10, Some(100)));
    for i in 0..5 {
        s.enqueue(
            0,
            Work {
                forced: true,
                ..work(i)
            },
            Origin::Edit,
        );
    }
    let first = start(&mut s, 0);
    assert!(s.file_ended(first.id, work(0).id));
    assert!(!s.file_ended(first.id, work(0).id));
    assert_eq!(step(&mut s, 99), Step::Idle(Some(100)));
    assert_eq!(step(&mut s, 100), Step::Cancel(first.id, Cancel::Timeout));
    s.finish(first.id, End::TimedOut, [(work(0).id, Report::Accepted)]);
    assert_eq!(phase(&s, 0), Phase::Settled);
    assert_eq!(s.queued().filter(|w| w.forced).count(), 4);
    let split = start(&mut s, 101);
    assert_eq!(split.files.len(), 2);
    s.finish(split.id, End::TimedOut, []);
    let single = start(&mut s, 201);
    assert_eq!(single.files.len(), 1);
    s.finish(single.id, End::TimedOut, []);
    assert_eq!(s.state(single.files[0]).unwrap().1, Phase::Unknown);
}

#[test]
fn absent_report_is_not_success_and_unstable_retries_are_bounded() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    s.enqueue(0, work(0), Origin::Edit);
    s.enqueue(0, work(1), Origin::Edit);
    for now in 0..3 {
        let t = start(&mut s, now);
        s.finish(t.id, End::Completed, [(work(1).id, Report::Unstable)]);
        assert_eq!(phase(&s, 0), Phase::Unknown);
    }
    assert_eq!(phase(&s, 1), Phase::Unknown);
    assert_eq!(step(&mut s, 3), Step::Idle(None));
}

#[test]
fn backlog_cancel_holds_only_backlog_and_restarts_at_last_queued_edit() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, work(0), Origin::Backlog);
    let first = start(&mut s, 0);
    s.enqueue(1, work(1), Origin::Edit);
    assert_eq!(step(&mut s, 1), Step::Cancel(first.id, Cancel::Backlog));
    s.finish(first.id, End::Cancelled, []);
    let edit = start(&mut s, 2);
    complete(&mut s, &edit);
    s.enqueue(10_000, work(2), Origin::Edit);
    let edit = start(&mut s, 10_000);
    complete(&mut s, &edit);
    assert_eq!(step(&mut s, 29_999), Step::Idle(Some(30_000)));
    assert_eq!(start(&mut s, 30_000).files, first.files);
}

#[test]
fn commit_releases_late_catch_up_but_not_next_revision_or_independent_cancel_timer() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, work(0), Origin::EditCatchUp);
    assert_eq!(step(&mut s, 119_999), Step::Idle(Some(120_000)));
    s.release_catch_up(Some(2));
    s.enqueue(
        119_999,
        Work {
            revision: 2,
            ..work(1)
        },
        Origin::EditCatchUp,
    );
    let first = start(&mut s, 119_999);
    assert_eq!(first.files.len(), 2);
    complete(&mut s, &first);
    s.enqueue(
        120_000,
        Work {
            revision: 3,
            ..work(2)
        },
        Origin::EditCatchUp,
    );
    s.enqueue(
        130_000,
        Work {
            revision: 4,
            ..work(3)
        },
        Origin::Edit,
    );
    let edit = start(&mut s, 130_000);
    complete(&mut s, &edit);
    assert_eq!(step(&mut s, 239_999), Step::Idle(Some(240_000)));
    assert_eq!(start(&mut s, 240_000).files, [work(2).id]);
}

#[test]
fn a_later_batch_does_not_cut_a_running_promotion_but_an_overrun_yields_once() {
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    s.enqueue(0, work(0), Origin::Backlog);
    let first = start(&mut s, 0);
    s.enqueue(1, work(1), Origin::Backlog);
    s.promote(1, &[work(0).id, work(1).id], 100);
    assert_eq!(step(&mut s, 1), Step::Idle(None));
    complete(&mut s, &first);
    let second = start(&mut s, 1);
    complete(&mut s, &second);
    s.enqueue(2, work(2), Origin::Edit);
    let third = start(&mut s, 2);
    s.enqueue(3, work(3), Origin::Edit);
    assert_eq!(step(&mut s, 30_001), Step::Idle(Some(30_002)));
    assert_eq!(step(&mut s, 30_002), Step::Cancel(third.id, Cancel::Yield));
    s.finish(third.id, End::Cancelled, []);
    assert_eq!(start(&mut s, 30_002).files, [work(3).id]);
}
