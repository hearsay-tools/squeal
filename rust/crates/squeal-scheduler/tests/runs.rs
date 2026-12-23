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
    assert!(s.file_ended(0, first.id, work(0).id));
    assert!(!s.file_ended(0, first.id, work(0).id));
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

fn rekey(s: &mut Scheduler, key: u32, revision: u64) {
    let mut w = work(0);
    w.key = format!("k0.{key}");
    w.revision = revision;
    s.enqueue(0, w, Origin::Edit);
}
/// Each run moves the key of its own file.
fn moves_its_key(s: &mut Scheduler, key: u32, revision: u64) {
    let t = start(s, 0);
    rekey(s, key, revision);
    s.finish(t.id, End::Completed, [(work(0).id, Report::Unstable)]);
}

/// 032-530
#[test]
fn a_key_that_moves_without_an_edit_during_every_run_is_given_up() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    rekey(&mut s, 0, 1);
    for key in 1..=4 {
        assert_eq!(phase(&s, 0), Phase::Queued);
        moves_its_key(&mut s, key, 1);
    }
    assert_eq!(phase(&s, 0), Phase::Unknown);
    assert_eq!(s.state(work(0).id).unwrap().0.key, "k0.4");
    assert_eq!(step(&mut s, 1), Step::Idle(None));
    // Moved while another file runs, perhaps by that run: still given up.
    s.enqueue(0, work(1), Origin::Edit);
    let other = start(&mut s, 0);
    rekey(&mut s, 5, 1);
    complete(&mut s, &other);
    assert_eq!(phase(&s, 0), Phase::Unknown);
    // With nothing running, or by an edit, it is a new selection.
    for (key, revision) in [(6, 1), (10, 2)] {
        rekey(&mut s, key, revision);
        for n in 1..=3 {
            moves_its_key(&mut s, key + n, revision);
            assert_eq!(phase(&s, 0), Phase::Queued);
        }
        moves_its_key(&mut s, key + 9, revision);
        assert_eq!(phase(&s, 0), Phase::Unknown);
    }
}

/// The engine asks before the last refusal, which must carry the reason.
#[test]
fn the_last_try_is_known_before_it_is_refused_by_either_count() {
    // Refused while its key moved, then refused at one key.
    for (moving, at_one_key) in [(0, 3), (1, 3), (2, 2), (3, 1)] {
        let mut s = Scheduler::new(Policy::new(2, 10, None));
        rekey(&mut s, 0, 1);
        for key in 1..=moving {
            moves_its_key(&mut s, key, 1);
        }
        for n in 1..=at_one_key {
            let t = start(&mut s, 0);
            let id = work(0).id;
            assert_eq!(s.last_try(t.id, id), n == at_one_key, "{moving} {n}");
            assert!(!s.last_try(t.id, work(1).id));
            s.finish(t.id, End::Completed, [(id, Report::Unstable)]);
            assert!(!s.last_try(t.id, id));
        }
        assert_eq!(phase(&s, 0), Phase::Unknown);
    }
}

#[test]
fn an_edit_or_an_accepted_run_ends_the_count_of_refused_runs() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    rekey(&mut s, 0, 1);
    for key in 1..=8 {
        moves_its_key(&mut s, key, u64::from(key) + 1);
        assert_eq!(phase(&s, 0), Phase::Queued);
    }
    for round in 1..=3 {
        for n in 0..3 {
            moves_its_key(&mut s, round * 10 + n, 9);
        }
        let t = start(&mut s, 0);
        complete(&mut s, &t);
        assert_eq!(phase(&s, 0), Phase::Settled);
        rekey(&mut s, round * 10 + 5, 9);
    }
    assert_eq!(phase(&s, 0), Phase::Queued);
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

#[test]
fn a_late_rekey_cannot_overwrite_a_newer_observation_of_the_same_content() {
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    let id = work(0).id;
    s.enqueue(0, work(0), Origin::Edit);
    let run = start(&mut s, 0);
    s.enqueue(
        1,
        Work {
            revision: 3,
            ..work(0)
        },
        Origin::Edit,
    );
    s.enqueue(
        2,
        Work {
            revision: 2,
            key: "obsolete".into(),
            ..work(0)
        },
        Origin::Edit,
    );
    assert_eq!(s.selected(run.id, id).unwrap().revision, 1);
    assert_eq!(s.state(id).unwrap().0.revision, 3);
    assert_eq!(step(&mut s, 2), Step::Idle(None));
    complete(&mut s, &run);
    assert_eq!(phase(&s, 0), Phase::Settled);
}

#[test]
fn forced_work_bypasses_cached_results_and_missing_files_are_not_resurrected() {
    let mut s = Scheduler::new(Policy::new(2, 2, None));
    assert!(s.cached(work(0)));
    s.enqueue(1, work(0), Origin::Edit);
    assert_eq!(step(&mut s, 1), Step::Idle(None));
    s.enqueue(
        2,
        Work {
            forced: true,
            ..work(0)
        },
        Origin::Edit,
    );
    assert!(!s.cached(work(0)));
    s.enqueue(2, work(1), Origin::Edit);
    let t = start(&mut s, 2);
    s.forget(work(1).id);
    s.finish(
        t.id,
        End::Completed,
        [
            (work(0).id, Report::Accepted),
            (work(0).id, Report::Accepted),
            (work(1).id, Report::Accepted),
        ],
    );
    assert_eq!(phase(&s, 0), Phase::Unknown);
    assert!(s.state(work(1).id).is_none());
}

#[test]
fn failure_to_submit_a_batch_does_not_consume_its_turn() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    s.enqueue(0, work(0), Origin::Backlog);
    s.enqueue(0, work(1), Origin::Backlog);
    s.promote(0, &[work(0).id], 100);
    let batch = start(&mut s, 1);
    s.finish(batch.id, End::NotStarted, []);
    let again = start(&mut s, 2);
    assert_eq!(again.files, batch.files);
}

#[test]
fn a_partially_superseded_tier_retains_untouched_results_and_rejects_stale_ones() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    for i in 0..2 {
        s.enqueue(0, work(i), Origin::Edit);
    }
    let tier = start(&mut s, 0);
    s.enqueue(
        1,
        Work {
            revision: 2,
            key: "changed".into(),
            ..work(1)
        },
        Origin::Edit,
    );
    assert_eq!(s.selected(tier.id, work(1).id).unwrap().key, "k1");
    assert!(s.file_ended(0, tier.id, work(0).id));
    assert_eq!(step(&mut s, 1), Step::Cancel(tier.id, Cancel::Superseded));
    complete(&mut s, &tier);
    assert_eq!(phase(&s, 0), Phase::Settled);
    assert_eq!(phase(&s, 1), Phase::Queued);
}
