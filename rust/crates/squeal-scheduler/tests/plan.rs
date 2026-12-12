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
