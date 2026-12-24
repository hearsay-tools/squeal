use squeal_scheduler::*;

fn work(path: u32) -> Work {
    Work::new(
        FileId { project: 0, path },
        format!("key-{path}"),
        1,
        Lane(0),
    )
}

fn start(s: &mut Scheduler, now: u64) -> Tier {
    match s.step(now, |ask| Some(Grant::local(ask.want))) {
        Step::Start(run) => run,
        other => panic!("expected a tier, got {other:?}"),
    }
}

#[test]
fn refused_grant_preserves_the_queue_and_actual_width_fits_the_wall() {
    let mut s = Scheduler::new(Policy::new(2, 20, Some(10_000)));
    for i in 0..6 {
        let mut w = work(i);
        w.duration_ms = Some(2_000);
        s.enqueue(0, w, Origin::Backlog);
    }
    let mut calls = 0;
    assert_eq!(
        s.step(0, |ask| {
            calls += 1;
            assert_eq!(ask.want, 6);
            None
        }),
        Step::Idle(Some(2_000))
    );
    assert_eq!(calls, 1);
    assert_eq!(s.queued().count(), 6);
    let Step::Start(run) = s.step(10, |_| Some(Grant::local(1))) else {
        panic!()
    };
    assert_eq!(run.files.len(), 2);
    assert_eq!(run.estimated_end, 4_010.0);
    assert_eq!(s.queued().count(), 4);
}

#[test]
fn failures_lead_their_group_and_busy_lanes_do_not_block_other_runners() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    for i in 0..5 {
        let mut w = work(i);
        w.priority = if i == 2 || i == 4 {
            Priority::Failing
        } else {
            Priority::Edited
        };
        if i == 3 {
            w.lane = Lane(1);
        }
        s.enqueue(
            0,
            w,
            if i == 4 {
                Origin::Backlog
            } else {
                Origin::Edit
            },
        );
    }
    let a = start(&mut s, 0);
    assert_eq!(a.kind, Kind::Edit);
    assert_eq!(a.files, [work(2).id, work(0).id]);
    assert_eq!(a.allocation, Allocation::Unleased);
    assert_eq!(start(&mut s, 0).files, [work(3).id]);
    assert_eq!(s.step(1, |_| unreachable!()), Step::Idle(None));
    assert_eq!(s.queued().count(), 2);
}

fn done(s: &mut Scheduler, tier: &Tier) {
    assert!(s.finish(
        tier.id,
        End::Completed,
        tier.files.iter().map(|&id| (id, Report::Accepted))
    ));
}

#[test]
fn promoted_order_survives_deadline_and_a_backlog_turn_separates_batches() {
    let mut s = Scheduler::new(Policy::new(2, 20, None));
    for i in 0..6 {
        let mut w = work(i);
        w.duration_ms = Some(10 + i as u64);
        s.enqueue(0, w, Origin::Backlog);
    }
    s.promote(0, &[work(0).id, work(1).id, work(2).id], 5);
    s.promote(1, &[work(1).id, work(3).id], 6);
    let t = start(&mut s, 10);
    assert_eq!(t.kind, Kind::Batch);
    assert_eq!(t.files, [work(2).id, work(1).id, work(0).id]);
    assert_eq!(t.estimated_end, 29.0);
    done(&mut s, &t);
    let turn = start(&mut s, 30);
    assert_eq!(turn.kind, Kind::Turn);
    assert_eq!(turn.files, [work(4).id, work(5).id]);
    done(&mut s, &turn);
    assert_eq!(start(&mut s, 40).files, [work(3).id]);
}

#[test]
fn batch_too_narrow_falls_back_to_unleased_edit_and_keeps_the_tail() {
    let mut s = Scheduler::new(Policy::new(2, 20, Some(10_000)));
    let ids: Vec<_> = (0..5).map(|i| work(i).id).collect();
    s.promote(0, &ids, 10);
    for i in 0..5 {
        s.enqueue(1, work(i), Origin::Backlog);
    }
    let Step::Start(t) = s.step(2, |_| Some(Grant::local(1))) else {
        panic!()
    };
    assert_eq!(t.allocation, Allocation::Unleased);
    assert_eq!(t.files, ids[..2]);
    s.finish(t.id, End::NotStarted, []);
    let Step::Start(t) = s.step(3, |_| None) else {
        panic!()
    };
    assert_eq!(t.files, ids[..2]);
    done(&mut s, &t);
    assert_eq!(start(&mut s, 10).files, ids[2..]);
}

#[test]
fn busy_non_cancelling_runner_refills_slots_beside_one_edit() {
    let mut s = Scheduler::new(Policy::new(2, 20, None));
    for i in 0..5 {
        s.enqueue(
            0,
            Work {
                slot: Some(1),
                placement: Placement::Remote(None),
                ..work(i)
            },
            Origin::Backlog,
        );
    }
    let first = start(&mut s, 0);
    assert_eq!(first.files.len(), 1);
    assert_eq!(start(&mut s, 0).files.len(), 1);
    assert_eq!(s.step(0, |_| unreachable!()), Step::Idle(None));
    s.enqueue(
        1,
        Work {
            slot: Some(1),
            placement: Placement::Remote(None),
            ..work(5)
        },
        Origin::Edit,
    );
    let edit = start(&mut s, 1);
    assert_eq!(edit.files, [work(5).id]);
    done(&mut s, &first);
    assert_eq!(start(&mut s, 2).files, [work(2).id]);
}

#[test]
fn backlog_gets_a_turn_after_four_edits_but_does_not_block_on_refusal() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, work(0), Origin::Backlog);
    for i in 1..7 {
        s.enqueue(0, work(i), Origin::Edit);
    }
    for _ in 0..4 {
        let t = start(&mut s, 0);
        assert_eq!(t.kind, Kind::Edit);
        done(&mut s, &t);
    }
    let Step::Start(t) = s.step(0, |_| None) else {
        panic!()
    };
    assert_eq!(t.kind, Kind::Edit);
    done(&mut s, &t);
    let turn = start(&mut s, 0);
    assert_eq!(turn.kind, Kind::Turn);
    assert_eq!(turn.files, [work(0).id]);
}

#[test]
fn a_wholly_remote_backlog_uses_no_local_offer_and_sizes_at_the_remote_width() {
    let mut s = Scheduler::new(Policy::new(2, 10, Some(10_000)));
    for i in 0..4 {
        s.enqueue(
            0,
            Work {
                placement: Placement::Remote(Some(1)),
                duration_ms: Some(2_000),
                ..work(i)
            },
            Origin::Backlog,
        );
    }
    let Step::Start(t) = s.step(0, |_| unreachable!()) else {
        panic!()
    };
    assert_eq!(t.allocation, Allocation::Remote(Some(1)));
    assert_eq!(t.files.len(), 2);
    assert_eq!(t.estimated_end, 4000.0);
}

#[test]
fn a_runner_minimum_is_real_and_the_grants_share_caps_backlog_wall() {
    let mut s = Scheduler::new(Policy::new(2, 20, Some(12_000)));
    for i in 0..10 {
        s.enqueue(
            0,
            Work {
                min_workers: 2,
                max_workers: 2,
                duration_ms: Some(1_000),
                ..work(i)
            },
            Origin::Backlog,
        );
    }
    assert_eq!(
        s.step(0, |ask| {
            assert_eq!((ask.least, ask.want), (2, 2));
            Some(Grant::local(1))
        }),
        Step::Idle(Some(2_000))
    );
    let Step::Start(t) = s.step(2, |_| {
        Some(Grant {
            workers: 2,
            full_width: Some(4),
            most: None,
            least: None,
            wait: false,
        })
    }) else {
        panic!()
    };
    assert_eq!(t.files.len(), 5);
    assert_eq!(t.estimated_end, 3_002.0);
}

#[test]
fn a_first_round_fits_and_leaves_the_other_part_for_the_next_tier() {
    let mut s = Scheduler::new(Policy::new(2, 20, Some(6_000)));
    for i in 0..5 {
        s.enqueue(
            0,
            Work {
                part: i % 2,
                duration_ms: Some(2_000),
                ..work(i)
            },
            Origin::Backlog,
        );
    }
    assert_eq!(start(&mut s, 0).files, [work(0).id, work(2).id, work(4).id]);
}

#[test]
fn a_promotion_can_overtake_a_deferred_batch_not_fall_through_its_key_barrier() {
    let mut s = Scheduler::new(Policy::new(2, 20, None));
    for i in 0..2 {
        s.enqueue(0, work(i), Origin::Backlog);
        s.promote(0, &[work(i).id], 10);
    }
    assert!(s.defer(work(0).id, "key-0", 20));
    let later = start(&mut s, 1);
    assert_eq!(later.files, [work(1).id]);
    assert_eq!(s.step(1, |_| None), Step::Idle(Some(20)));
    done(&mut s, &later);
    assert_eq!(start(&mut s, 20).files, [work(0).id]);
}

#[test]
fn dormant_holds_local_too_and_rebind_refreshes_the_remote_grant() {
    let mut s = Scheduler::new(Policy::new(2, 20, None));
    s.enqueue(0, work(1), Origin::Backlog);
    s.remote_dormant(true);
    assert_eq!(
        s.step(1, |_| panic!("local admission while dormant")),
        Step::Idle(None)
    );
    s.refresh_routes(|_| (Placement::Remote(Some(3)), Placement::Local));
    s.remote_dormant(false);
    let Step::Start(tier) = s.step(2, |_| panic!("remote took a local permit")) else {
        panic!()
    };
    assert_eq!(tier.allocation, Allocation::Remote(Some(3)));
}

#[test]
fn unbound_refusal_distinguishes_an_owed_request() {
    assert_eq!(
        RemoteUnbound::new("no pool free", false, true).to_string(),
        "remote no pool free"
    );
    assert_eq!(
        RemoteUnbound::new("waiting", true, false).to_string(),
        "remote waiting; nothing runs until a lease is claimed"
    );
    assert_eq!(
        RemoteUnbound::new("waiting", true, true).to_string(),
        "remote waiting; the request runs once a lease is claimed"
    );
}

/// 032-560: what changed before the daemon started is an edit's work, behind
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
