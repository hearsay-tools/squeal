use squeal_scheduler::*;

fn promoted(placements: &[Placement], timeout_ms: Option<u64>) -> Scheduler {
    let mut scheduler = Scheduler::new(Policy::new(2, 20, timeout_ms));
    let mut ids = Vec::new();
    for (path, &placement) in placements.iter().enumerate() {
        let id = FileId {
            project: 0,
            path: path.try_into().unwrap(),
        };
        let mut work = Work::new(id, format!("key-{path}"), 1, Lane(0));
        work.promoted_placement = placement;
        work.duration_ms = Some(2_000);
        scheduler.enqueue(0, work, Origin::Backlog);
        ids.push(id);
    }
    scheduler.promote(0, &ids, 100_000);
    scheduler
}

#[test]
fn remote_batch_starts_without_a_local_offer_even_below_edit_width() {
    let mut scheduler = promoted(&[Placement::Remote(Some(1)); 6], Some(12_000));
    let Step::Start(tier) = scheduler.step(17, |_| panic!("asked for local capacity")) else {
        panic!()
    };
    assert_eq!(tier.kind, Kind::Batch);
    assert_eq!(tier.allocation, Allocation::Remote(Some(1)));
    assert_eq!(tier.files.len(), 3);
    assert_eq!(tier.estimated_end, 6_017.0);
    assert_eq!(scheduler.queued().count(), 3);
}

#[test]
fn cold_batch_uses_one_worker_for_both_sizing_and_estimate() {
    let mut scheduler = promoted(&[Placement::Remote(None); 6], Some(12_000));
    let Step::Start(tier) = scheduler.step(17, |_| panic!("asked for local capacity")) else {
        panic!()
    };
    assert_eq!(tier.allocation, Allocation::Remote(None));
    assert_eq!(tier.files.len(), 3);
    assert_eq!(tier.estimated_end, 6_017.0);
    assert_eq!(tier.deadline, Some(12_017));
}

#[test]
fn local_and_mixed_batches_use_half_the_timeout_at_the_local_grant() {
    for first_local in [0, 1] {
        let mut routes = [Placement::Remote(Some(2)); 10];
        routes[first_local] = Placement::Local;
        let mut scheduler = promoted(&routes, Some(12_000));
        let Step::Start(tier) = scheduler.step(17, |ask| {
            assert_eq!(ask.kind, Kind::Batch);
            Some(Grant {
                workers: 4,
                full_width: Some(8),
                most: None,
                least: None,
                wait: false,
            })
        }) else {
            panic!()
        };
        assert_eq!(tier.allocation, Allocation::Local(4));
        assert_eq!(tier.files.len(), 9);
        assert_eq!(tier.estimated_end, 6_017.0);
    }
}

#[test]
fn a_local_file_past_the_remote_wall_cannot_change_the_pick() {
    let mut routes = [Placement::Remote(Some(2)); 10];
    routes[5] = Placement::Local;
    let mut scheduler = promoted(&routes, Some(12_000));
    let Step::Start(tier) = scheduler.step(17, |_| panic!("asked for local capacity")) else {
        panic!()
    };
    assert_eq!(tier.allocation, Allocation::Remote(Some(2)));
    assert_eq!(tier.files.len(), 5);
    assert_eq!(scheduler.queued().count(), 5);
}

#[test]
fn a_local_file_that_wont_fit_on_replay_leaves_the_remote_prefix_intact() {
    let mut routes = [Placement::Remote(Some(4)); 10];
    routes[6] = Placement::Local;
    let mut scheduler = promoted(&routes, Some(12_000));
    let Step::Start(tier) = scheduler.step(17, |_| Some(Grant::local(2))) else {
        panic!()
    };
    assert_eq!(tier.allocation, Allocation::Remote(Some(4)));
    assert_eq!(tier.files.len(), 6);
    assert_eq!(tier.estimated_end, 4_517.0);
    assert_eq!(scheduler.queued().count(), 4);
}

#[test]
fn a_background_remote_does_not_send_a_local_promotion_away() {
    let mut scheduler = promoted(&[Placement::Local; 6], Some(12_000));
    let pending: Vec<_> = scheduler.queued().cloned().collect();
    for mut work in pending {
        work.placement = Placement::Remote(Some(1));
        scheduler.enqueue(1, work, Origin::Backlog);
    }
    let Step::Start(tier) = scheduler.step(17, |_| Some(Grant::local(2))) else {
        panic!()
    };
    assert_eq!(tier.allocation, Allocation::Local(2));
    assert_eq!(tier.files.len(), 5);
    assert_eq!(tier.estimated_end, 6_017.0);
}

#[test]
fn route_change_before_submission_replans_the_batch_locally() {
    let mut scheduler = promoted(&[Placement::Remote(Some(2)); 4], None);
    let Step::Start(remote) = scheduler.step(1, |_| unreachable!()) else {
        panic!()
    };
    let mut moved = scheduler
        .selected(remote.id, remote.files[0])
        .unwrap()
        .clone();
    assert!(scheduler.finish(remote.id, End::NotStarted, []));
    moved.promoted_placement = Placement::Local;
    scheduler.enqueue(2, moved, Origin::Backlog);
    let Step::Start(local) = scheduler.step(3, |_| Some(Grant::local(3))) else {
        panic!()
    };
    assert_eq!(local.allocation, Allocation::Local(3));
    assert_eq!(local.files, remote.files);
}

#[test]
fn mixed_batch_falls_back_to_an_edit_without_consuming_the_tail() {
    for offer in [None, Some(Grant::local(1))] {
        let mut routes = [Placement::Remote(Some(2)); 6];
        routes[1] = Placement::Local;
        let mut scheduler = promoted(&routes, Some(12_000));
        let Step::Start(tier) = scheduler.step(17, |_| offer) else {
            panic!()
        };
        assert_eq!(tier.kind, Kind::Batch);
        assert_eq!(tier.allocation, Allocation::Unleased);
        assert_eq!(tier.files.len(), 2);
        assert_eq!(tier.estimated_end, 3_017.0);
        assert!(scheduler.finish(
            tier.id,
            End::Completed,
            tier.files.into_iter().map(|id| (id, Report::Accepted))
        ));
        let Step::Start(tail) = scheduler.step(3017, |_| unreachable!()) else {
            panic!()
        };
        assert_eq!(tail.allocation, Allocation::Remote(Some(2)));
        assert_eq!(tail.files.len(), 4);
    }
}
