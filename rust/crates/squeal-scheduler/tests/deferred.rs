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
