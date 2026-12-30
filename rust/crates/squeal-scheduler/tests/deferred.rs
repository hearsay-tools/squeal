use squeal_scheduler::*;

fn file(path: u32) -> Work {
    Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0))
}
fn slow(path: u32) -> Work {
    Work {
        group: Some(1),
        lane: Lane(1),
        ..file(path)
    }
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
fn scheduler(moment: Moment) -> Scheduler {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    s.configure_group(1, Group::slow(moment, 2));
    s
}

#[test]
fn continuous_quiet_tracks_the_latest_revision_then_runs_one_tier_of_one_part() {
    let mut s = scheduler(Moment::Edit { quiet_ms: 100 });
    s.note_revision(0);
    for i in 0..4 {
        s.enqueue(0, slow(i), Origin::Edit);
    }
    assert_eq!(step(&mut s, 99), Step::Idle(Some(100)));
    s.note_revision(99);
    assert_eq!(step(&mut s, 100), Step::Idle(Some(199)));
    let t = start(&mut s, 199);
    assert_eq!(t.kind, Kind::Slow);
    assert_eq!(t.files.len(), 2);
    s.enqueue(200, file(5), Origin::Edit);
    assert_eq!(start(&mut s, 200).kind, Kind::Edit);
    assert_eq!(step(&mut s, 201), Step::Idle(None));
}

#[test]
fn named_wait_is_not_an_idle_trigger_and_a_request_does_not_bypass_edits() {
    let mut s = scheduler(Moment::Pause);
    let id = slow(0).id;
    s.enqueue(0, slow(0), Origin::Backlog);
    s.promote(0, &[id], 10);
    assert_eq!(step(&mut s, 0), Step::Idle(Some(15_000)));
    s.enqueue(1, file(1), Origin::Edit);
    let edit = start(&mut s, 1);
    assert!(s.request(id, "k0"));
    assert_eq!(step(&mut s, 2), Step::Idle(None));
    s.finish(edit.id, End::Completed, [(file(1).id, Report::Accepted)]);
    assert_eq!(start(&mut s, 3).files, [id]);
}

#[test]
fn manual_and_commit_groups_reject_stale_requests() {
    for moment in [Moment::Manual, Moment::Commit] {
        let mut s = scheduler(moment);
        let id = slow(0).id;
        s.enqueue(0, slow(0), Origin::Backlog);
        assert!(s.request(id, "k0"));
        s.enqueue(
            1,
            Work {
                revision: 2,
                key: "next".into(),
                ..slow(0)
            },
            Origin::Edit,
        );
        assert!(!s.request(id, "k0"));
        assert_eq!(step(&mut s, 100_000), Step::Idle(None));
        assert!(s.request(id, "next"));
        assert_eq!(start(&mut s, 100_000).files, [id]);
    }
}

/// 032-585. Such a group has no moment of its own that could end a rest.
#[test]
fn a_file_of_a_manual_or_commit_group_rests_until_somebody_asks() {
    for moment in [Moment::Manual, Moment::Commit] {
        let mut s = scheduler(moment);
        let id = slow(0).id;
        s.enqueue(0, slow(0), Origin::Backlog);
        let refused = |s: &mut Scheduler| {
            let t = start(s, 0);
            let told = s.rests_if_refused(t.id, id);
            s.finish(t.id, End::Completed, [(id, Report::Unstable)]);
            told.map(|r| (r.runs, r.wait_ms))
        };
        for _ in 0..2 {
            assert!(s.request(id, "k0"));
            assert_eq!(refused(&mut s), None);
            assert_eq!(refused(&mut s), None);
            assert_eq!(refused(&mut s), Some((3, None)));
            assert!(s.rests(id));
            assert_eq!(step(&mut s, 10_000_000), Step::Idle(None));
        }
        // A commit without a change of the file's inputs: one run.
        s.ask_commit(id, "k0");
        if moment == Moment::Commit {
            assert_eq!(refused(&mut s), Some((4, None)));
        }
        assert!(s.rests(id));
        assert_eq!(step(&mut s, 10_000_000), Step::Idle(None));
    }
}

#[test]
fn load_budget_only_drains_while_deferred_and_exhaustion_narrows_the_tier() {
    let mut s = scheduler(Moment::Pause);
    s.set_idle(true);
    s.configure_group(
        1,
        Group {
            max_defer_ms: Some(50),
            ..Group::slow(Moment::Pause, 2)
        },
    );
    s.set_overloaded(1, true);
    for i in 0..3 {
        s.enqueue(0, slow(i), Origin::Backlog);
    }
    assert_eq!(step(&mut s, 0), Step::Idle(Some(50)));
    s.hold_until(Some(100));
    assert_eq!(step(&mut s, 10), Step::Idle(Some(100)));
    assert_eq!(step(&mut s, 100), Step::Idle(Some(140)));
    assert_eq!(start(&mut s, 140).files.len(), 1);
}

#[test]
fn holds_prevent_admission_not_timeouts_and_retries_need_no_edit() {
    let mut s = Scheduler::new(Policy::new(1, 10, Some(20)));
    s.enqueue(0, file(0), Origin::Edit);
    let t = start(&mut s, 0);
    s.hold_until(Some(100));
    s.enqueue(1, file(1), Origin::Edit);
    assert_eq!(step(&mut s, 1), Step::Idle(Some(20)));
    assert_eq!(step(&mut s, 20), Step::Cancel(t.id, Cancel::Timeout));
    s.finish(t.id, End::TimedOut, []);
    assert_eq!(step(&mut s, 21), Step::Idle(Some(100)));
    assert!(s.defer(file(1).id, "k1", 150));
    assert_eq!(step(&mut s, 100), Step::Idle(Some(150)));
    assert_eq!(start(&mut s, 150).files, [file(1).id]);
}

#[test]
fn an_unasked_manual_group_does_not_hold_a_follower_or_lend_it_capacity() {
    let mut s = scheduler(Moment::Manual);
    s.configure_group(
        2,
        Group {
            after: vec![1],
            workers_per_file: 2,
            ..Group::slow(Moment::Stop, 4)
        },
    );
    s.set_idle(true);
    s.enqueue(0, slow(0), Origin::Edit);
    for i in 1..5 {
        s.enqueue(
            0,
            Work {
                group: Some(2),
                lane: Lane(2),
                ..file(i)
            },
            Origin::Edit,
        );
    }
    let Step::Start(t) = s.step(1, |ask| {
        assert_eq!((ask.lane, ask.least, ask.want), (Lane(2), 2, 8));
        Some(Grant::local(5))
    }) else {
        panic!()
    };
    assert_eq!(t.files.len(), 2);
    assert_eq!(t.allocation, Allocation::Local(4));
    assert_eq!(s.queued().count(), 3);
}

/// 032-903: only a group that has files to start wants to know of a pause.
#[test]
fn a_group_at_pause_or_stop_asks_whether_an_agent_works() {
    for moment in [Moment::Pause, Moment::Stop] {
        let mut s = scheduler(moment);
        step(&mut s, 0);
        assert!(!s.asks_idle());
        s.enqueue(0, slow(0), Origin::Edit);
        assert_eq!(step(&mut s, 0), Step::Idle(Some(15_000)));
        assert!(s.asks_idle());
        s.set_idle(false);
        assert_eq!(step(&mut s, 1), Step::Idle(Some(15_001)));
        assert!(!s.asks_idle());
        s.set_idle(None);
        step(&mut s, 2);
        assert!(s.asks_idle());
        s.set_idle(true);
        assert_eq!(start(&mut s, 3).kind, Kind::Slow);
    }
    for moment in [Moment::Edit { quiet_ms: 0 }, Moment::Commit, Moment::Manual] {
        let mut s = scheduler(moment);
        s.enqueue(0, slow(0), Origin::Edit);
        step(&mut s, 0);
        assert!(!s.asks_idle());
    }
}

#[test]
fn a_refused_group_leaves_files_pending_and_the_next_group_can_start() {
    let mut s = scheduler(Moment::Pause);
    s.set_idle(true);
    s.configure_group(2, Group::slow(Moment::Pause, 1));
    s.enqueue(0, slow(0), Origin::Backlog);
    s.enqueue(
        0,
        Work {
            group: Some(2),
            lane: Lane(2),
            ..file(1)
        },
        Origin::Edit,
    );
    let mut asks = vec![];
    let Step::Start(t) = s.step(10, |ask| {
        asks.push(ask.lane);
        (ask.lane == Lane(2)).then_some(Grant::local(1))
    }) else {
        panic!()
    };
    assert_eq!(asks, [Lane(1), Lane(2)]);
    assert_eq!(t.files, [file(1).id]);
    assert_eq!(s.step(10, |_| None), Step::Idle(Some(15_010)));
}

#[test]
fn commit_release_does_not_end_the_cancel_clock_and_run_all_does() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, file(0), Origin::Backlog);
    let run = start(&mut s, 0);
    s.enqueue(1, file(1), Origin::Edit);
    assert_eq!(step(&mut s, 1), Step::Cancel(run.id, Cancel::Backlog));
    s.finish(run.id, End::Cancelled, []);
    let edit = start(&mut s, 1);
    s.finish(edit.id, End::Completed, [(file(1).id, Report::Accepted)]);
    s.release_catch_up(Some(1));
    s.enqueue(10, file(2), Origin::EditCatchUp);
    assert_eq!(step(&mut s, 11), Step::Idle(Some(20_010)));
    s.release_all();
    assert_eq!(start(&mut s, 12).files, [file(2).id, file(0).id]);
}

#[test]
fn a_refused_post_batch_turn_only_asks_once_per_lane() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, file(0), Origin::Backlog);
    s.enqueue(0, file(1), Origin::Backlog);
    s.promote(0, &[file(0).id], 50);
    let t = start(&mut s, 0);
    s.finish(t.id, End::Completed, [(file(0).id, Report::Accepted)]);
    let mut asks = 0;
    assert_eq!(
        s.step(1, |_| {
            asks += 1;
            None
        }),
        Step::Idle(Some(2_001))
    );
    assert_eq!(asks, 1);
}

#[test]
fn a_remote_group_is_sized_by_its_live_grant_without_a_local_offer() {
    let mut s = scheduler(Moment::Edit { quiet_ms: 0 });
    for i in 0..3 {
        s.enqueue(0, slow(i), Origin::Edit);
    }
    s.refresh_routes(|_| (Placement::Remote(Some(1)), Placement::Local));
    let Step::Start(t) = s.step(1, |_| panic!("no local permit")) else {
        panic!("remote group stalled")
    };
    assert_eq!(t.allocation, Allocation::Remote(Some(1)));
    assert_eq!(t.files.len(), 1);
}

#[test]
fn crossed_claims_fill_the_tier_then_end_at_the_waiters_deadline() {
    for (timeout, bound) in [(Some(50), 6050), (None, 600_000)] {
        let mut s = Scheduler::new(Policy::new(2, 10, timeout));
        for i in 0..4 {
            s.enqueue(1, file(i), Origin::Backlog);
        }
        let id = file(0).id;
        assert!(s.wait_on_peer(2, id, "k0", Some(Peer::Running("peer".into()))));
        let t = start(&mut s, 2);
        assert!(!t.files.contains(&id));
        assert!(t.files.len() >= 2);
        assert!(s.wait_on_peer(bound, id, "k0", Some(Peer::Running("peer".into()))));
        assert!(!s.wait_on_peer(bound + 2, id, "k0", Some(Peer::Running("peer".into()))));
        assert_eq!(s.share(id, "k0", bound + 2), Some((false, None)));
    }
}

#[test]
fn explicit_edited_forced_and_second_work_does_not_wait_for_a_peer() {
    for mode in ["named", "await", "force", "edit", "second", "rekey"] {
        let mut s = Scheduler::new(Policy::new(2, 10, None));
        let id = file(0).id;
        s.enqueue(1, file(0), Origin::Backlog);
        assert!(s.wait_on_peer(2, id, "k0", Some(Peer::Running("peer".into()))));
        match mode {
            "named" => s.promote(3, &[id], 100),
            "await" => s.await_result(id, "k0"),
            "force" => s.enqueue(
                3,
                Work {
                    forced: true,
                    ..file(0)
                },
                Origin::Backlog,
            ),
            "edit" => s.enqueue(3, file(0), Origin::Edit),
            "second" => s.enqueue(
                3,
                Work {
                    forced: true,
                    second: true,
                    ..file(0)
                },
                Origin::Backlog,
            ),
            _ => s.enqueue(
                3,
                Work {
                    key: "new".into(),
                    ..file(0)
                },
                Origin::Backlog,
            ),
        }
        assert!(
            !s.wait_on_peer(3, id, "k0", Some(Peer::Running("peer".into()))),
            "{mode}"
        );
        assert_eq!(start(&mut s, 3).files, [id]);
        // The writer probes after selection. A forced checkpoint or retry
        // must not even ask about a stored result, let alone wait for it.
        if matches!(mode, "force" | "second" | "edit") {
            assert_eq!(s.share(id, "k0", 3), None, "{mode}");
        }
    }
}

/// 032-1230. A changed source marks each file that reads it. Only the first
/// tests of the edit are its own, and a new listing of the rest ends no wait.
#[test]
fn what_an_edit_leaves_to_catch_up_waits_for_a_peer() {
    let edited = || Work {
        edited: true,
        ..file(0)
    };
    let id = edited().id;
    let peer = || Some(Peer::Running("peer".into()));
    for origin in [Origin::EditCatchUp, Origin::CatchUp, Origin::Backlog] {
        let mut s = Scheduler::new(Policy::new(2, 10, None));
        s.enqueue(1, edited(), origin);
        assert_eq!(s.share(id, "k0", 2), Some((true, None)), "{origin:?}");
        assert!(s.wait_on_peer(2, id, "k0", peer()), "{origin:?}");
        s.enqueue(3, edited(), origin);
        assert_eq!(s.waiting_for(id, 3), Some("peer"), "{origin:?}");
        // The first edit that has it among its own tests does not wait on.
        s.enqueue(4, edited(), Origin::Edit);
        assert_eq!(s.waiting_for(id, 4), None, "{origin:?}");
        assert_eq!(s.share(id, "k0", 4), None, "{origin:?}");
        assert!(!s.wait_on_peer(4, id, "k0", peer()), "{origin:?}");
        assert_eq!(start(&mut s, 4).files, [id], "{origin:?}");
    }
}

/// The owner is cut and claims the key again, over and over. The waiter's time
/// goes on through all of that.
#[test]
fn an_owner_that_claims_again_and_again_is_not_waited_for_longer() {
    let mut s = Scheduler::new(Policy::new(2, 10, Some(1_000)));
    let id = file(0).id;
    let peer = || Some(Peer::Running("peer".into()));
    let work = || Work {
        edited: true,
        ..file(0)
    };
    s.enqueue(0, work(), Origin::EditCatchUp);
    assert!(s.wait_on_peer(1, id, "k0", peer()));
    for now in (500..7_000).step_by(500) {
        assert!(s.release_peer(id, "k0", "peer"));
        s.enqueue(now, work(), Origin::EditCatchUp);
        assert!(s.wait_on_peer(now, id, "k0", peer()), "{now}");
    }
    assert!(!s.wait_on_peer(7_001, id, "k0", peer()));
    // Each of these edits also asked for a quiet time.
    s.release_catch_up(None);
    assert_eq!(start(&mut s, 7_001).files, [id]);
}
