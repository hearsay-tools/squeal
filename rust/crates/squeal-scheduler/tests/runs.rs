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
    // The missing one gets no more runs, the refused one waits.
    assert_eq!(step(&mut s, 3), Step::Idle(Some(30_003)));
    assert_eq!(start(&mut s, 30_003).files, [work(1).id]);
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

/// When the file runs next, seen from `now`: 0 is at once.
fn next(s: &mut Scheduler, now: u64) -> u64 {
    match step(s, now) {
        Step::Start(t) => {
            s.finish(t.id, End::NotStarted, []);
            0
        }
        Step::Idle(at) => at.unwrap() - now,
        step => panic!("{step:?}"),
    }
}

/// 032-585. Refused at one key, or moving it with every run: the same row.
#[test]
fn refused_runs_follow_at_once_three_times_and_then_after_a_growing_rest() {
    for moving in [false, true] {
        let mut s = Scheduler::new(Policy::new(2, 10, None));
        rekey(&mut s, 0, 1);
        let mut now = 0;
        let mut waits = vec![];
        for n in 1..=9 {
            let t = start(&mut s, now);
            let id = work(0).id;
            let told = s.rests_if_refused(t.id, id);
            assert_eq!(s.rests_if_refused(t.id, work(1).id), None);
            now += 5_000;
            if moving {
                rekey(&mut s, n, 1 + u64::from(n));
                assert_eq!(phase(&s, 0), Phase::Queued, "the run is still open");
                assert_eq!(s.rests_if_refused(t.id, id), told);
            }
            s.finish(t.id, End::Completed, [(id, Report::Unstable)]);
            let rests = phase(&s, 0) == Phase::Unknown;
            assert_eq!((rests, s.resting().count()), (n > 2, usize::from(n > 2)));
            let wait = next(&mut s, now);
            assert_eq!(
                told.map(|r| (r.runs, r.wait_ms)),
                (n > 2).then_some((n, Some(wait)))
            );
            waits.push(wait / 1000);
            now += wait;
        }
        assert_eq!(waits, [0, 0, 30, 60, 120, 240, 480, 600, 600]);
    }
}

fn rests(s: &mut Scheduler) {
    for _ in 0..3 {
        let t = start(s, 0);
        s.finish(t.id, End::Completed, [(work(0).id, Report::Unstable)]);
    }
    assert_eq!(next(s, 0), 30_000);
    assert_eq!(phase(s, 0), Phase::Unknown);
}

#[test]
fn what_is_known_as_an_edit_or_asked_for_runs_at_once_and_starts_the_row_again() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    rekey(&mut s, 0, 1);
    rests(&mut s);
    // The key moved while no run of the file was open.
    rekey(&mut s, 1, 2);
    rests(&mut s);
    // `squeal run` of the waiting file, and `squeal retry`.
    assert!(s.request(work(0).id, "k0.1"));
    rests(&mut s);
    let mut w = work(0);
    (w.key, w.revision, w.forced) = ("k0.1".into(), 2, true);
    s.enqueue(0, w.clone(), Origin::Backlog);
    rests(&mut s);
    // Its code changed during the very run after which it would rest.
    rekey(&mut s, 2, 3);
    for _ in 0..2 {
        let t = start(&mut s, 0);
        s.finish(t.id, End::Completed, [(w.id, Report::Unstable)]);
    }
    let t = start(&mut s, 0);
    (w.key, w.revision, w.forced, w.edited) = ("k0.3".into(), 4, false, true);
    s.enqueue(0, w, Origin::Edit);
    assert_eq!(s.rests_if_refused(t.id, work(0).id), None);
    s.finish(t.id, End::Completed, []);
    rests(&mut s);
    // An accepted run after the rest.
    let t = start(&mut s, 30_000);
    complete(&mut s, &t);
    rekey(&mut s, 4, 5);
    rests(&mut s);
}

/// 032-613. A folder outside moves the key while no run of the file is open.
#[test]
fn what_moves_outside_in_a_rest_starts_it_again_at_the_same_length() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    let outside = |s: &mut Scheduler, now, revision: u64| {
        let mut w = work(0);
        (w.key, w.revision, w.outside) = (format!("o{revision}"), revision, true);
        s.enqueue(now, w, Origin::Edit);
    };
    rekey(&mut s, 0, 1);
    rests(&mut s);
    for n in 0..5 {
        let now = n * 25_000;
        outside(&mut s, now, 2 + n);
        assert_eq!((next(&mut s, now), phase(&s, 0)), (30_000, Phase::Unknown));
    }
    // The rest has ended, but its run has not begun.
    assert_eq!(next(&mut s, 130_000), 0);
    outside(&mut s, 130_000, 7);
    assert_eq!(next(&mut s, 130_000), 30_000);
    let refused = |s: &mut Scheduler, now| {
        let t = start(s, now);
        s.finish(t.id, End::Completed, [(work(0).id, Report::Unstable)]);
    };
    refused(&mut s, 160_000);
    assert_eq!(next(&mut s, 160_000), 60_000);
    refused(&mut s, 220_000);
    // The runs wrote it themselves.
    s.rest_briefly(work(0).id);
    outside(&mut s, 220_000, 8);
    assert_eq!(next(&mut s, 220_000), 30_000);
    // Who asks does not wait, and a result ends the row.
    assert!(s.request(work(0).id, "o8"));
    outside(&mut s, 220_000, 9);
    rests(&mut s);
    let t = start(&mut s, 30_000);
    complete(&mut s, &t);
    outside(&mut s, 40_000, 10);
    assert_eq!(phase(&s, 0), Phase::Queued);
    rests(&mut s);
}

/// 032-1394. Nobody moves now what refused its runs, which one run shows at once.
/// What the test moves itself refuses that one too, and there is no other.
#[test]
fn a_first_rest_can_end_with_one_run() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let id = work(0).id;
    rekey(&mut s, 0, 1);
    // It does not rest yet.
    assert!(!s.try_now(0, id, false));
    rests(&mut s);
    assert!(s.try_now(100, id, false));
    let t = start(&mut s, 100);
    s.finish(t.id, End::Completed, [(id, Report::Unstable)]);
    assert_eq!(next(&mut s, 200), 60_000);
    assert!(!s.try_now(300, id, false));
    assert_eq!((next(&mut s, 300), phase(&s, 0)), (59_900, Phase::Unknown));
    // It was somebody else, who has ended.
    assert!(s.try_now(400, id, true));
    for _ in 0..3 {
        let t = start(&mut s, 400);
        s.finish(t.id, End::Completed, [(id, Report::Unstable)]);
    }
    assert_eq!(next(&mut s, 400), 30_000);
}

/// The rest begins when the run has ended, also if the key moved at its start.
#[test]
fn a_long_run_is_no_part_of_the_rest_and_a_second_move_counts_once() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    rekey(&mut s, 0, 1);
    for key in 1..=2 {
        moves_its_key(&mut s, key, 1);
    }
    let t = start(&mut s, 0);
    rekey(&mut s, 3, 2);
    rekey(&mut s, 4, 3);
    assert_eq!(step(&mut s, 0), Step::Cancel(t.id, Cancel::Superseded));
    // Another lane goes on meanwhile.
    s.enqueue(
        0,
        Work {
            lane: Lane(7),
            ..work(1)
        },
        Origin::Edit,
    );
    let other = start(&mut s, 50_000);
    complete(&mut s, &other);
    assert!(!matches!(step(&mut s, 90_000), Step::Start(_)));
    s.finish(t.id, End::Cancelled, []);
    assert_eq!(next(&mut s, 100_000), 30_000);
    assert_eq!(next(&mut s, 129_999), 1);
    assert_eq!(next(&mut s, 130_000), 0);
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

/// 032-673. A caller that finds an entry at an old key when it starts the tier
/// takes the start back and names the key. Nothing else of the tier changes.
#[test]
fn a_file_at_an_old_key_is_queued_again_at_the_new_one() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    s.enqueue(0, work(0), Origin::Edit);
    s.enqueue(0, work(1), Origin::Edit);
    let t = start(&mut s, 0);
    assert_eq!(t.files, [work(0).id, work(1).id]);
    assert!(s.finish(t.id, End::NotStarted, []));
    let mut w = work(0);
    w.key = "b".into();
    s.enqueue(1, w, Origin::Backlog);
    let again = start(&mut s, 1);
    assert_eq!((again.kind, &again.files), (Kind::Edit, &t.files));
    assert_eq!(s.selected(again.id, work(0).id).unwrap().key, "b");
    assert_eq!(s.selected(again.id, work(1).id).unwrap().key, "k1");
    complete(&mut s, &again);
    assert_eq!(step(&mut s, 2), Step::Idle(None));
}

/// 032-674. The second edit reaches the file only by what its run has read,
/// so the engine files it as catch-up of that edit.
#[test]
fn an_edited_file_whose_run_an_edit_overtook_does_not_wait_for_quiet() {
    let rekeyed = |n: u64| Work {
        key: format!("new{n}"),
        revision: n,
        ..work(0)
    };
    for (first, at_once) in [(Origin::Edit, true), (Origin::Backlog, false)] {
        let mut s = Scheduler::new(Policy::new(5, 10, None));
        s.enqueue(0, work(0), first);
        let run = start(&mut s, 0);
        s.enqueue(1_000, rekeyed(2), Origin::EditCatchUp);
        s.finish(run.id, End::Completed, [(work(0).id, Report::Unstable)]);
        if at_once {
            assert_eq!(start(&mut s, 1_000).files, [work(0).id]);
        } else {
            assert_eq!(step(&mut s, 1_000), Step::Idle(Some(121_000)));
        }
    }
}

/// 032-737. The reason of a file without a result is written before `finish`.
#[test]
fn leaves_unknown_says_beforehand_what_finish_does() {
    let ends = [
        End::Completed,
        End::Cancelled,
        End::Returned,
        End::TimedOut,
        End::Lost,
        End::NotStarted,
    ];
    let reports = [None, Some(Report::Accepted), Some(Report::Unknown)];
    let mut unknown = 0;
    for files in [1, 2] {
        for late in [false, true] {
            for end in ends {
                for report in reports {
                    let mut s = Scheduler::new(Policy::new(2, 10, Some(100)));
                    (0..files).for_each(|i| s.enqueue(0, work(i), Origin::Edit));
                    let t = start(&mut s, 0);
                    if late {
                        assert_eq!(step(&mut s, 100), Step::Cancel(t.id, Cancel::Timeout));
                    }
                    let said = s.leaves_unknown(t.id, end, report);
                    s.finish(t.id, end, report.map(|r| (work(0).id, r)));
                    let is = phase(&s, 0) == Phase::Unknown;
                    assert_eq!(said, is, "{files} {late} {end:?} {report:?}");
                    unknown += usize::from(is);
                }
            }
        }
    }
    assert!(unknown > 0);
}
