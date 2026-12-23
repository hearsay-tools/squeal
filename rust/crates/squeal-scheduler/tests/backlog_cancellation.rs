//! 032-354: `backlog_cancellation` is `preempt`'s backlog rule for one
//! running backlog tier, for an owner that cannot `step` while it runs.
use squeal_scheduler::*;

fn work(path: u32) -> Work {
    Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0))
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    let Step::Start(t) = s.step(now, |ask| Some(Grant::local(ask.want))) else {
        panic!("expected a tier")
    };
    t
}
fn complete(s: &mut Scheduler, t: &Tier) {
    let files = t.files.iter().map(|&id| (id, Report::Accepted));
    assert!(s.finish(t.id, End::Completed, files));
}
fn backlog(s: &mut Scheduler) -> Tier {
    for n in 0..3 {
        s.enqueue(0, work(n), Origin::Backlog);
    }
    let t = start(s, 0);
    assert_eq!(t.kind, Kind::Backlog);
    assert_eq!(t.files.len(), 3);
    t
}

#[test]
fn an_edit_cuts_the_backlog_tier_once_and_starts_the_quiet_wait() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let tier = backlog(&mut s);
    assert_eq!(s.backlog_cancellation(1, tier.id), None, "no demand yet");
    s.enqueue(1, work(9), Origin::Edit);
    assert_eq!(s.backlog_cancellation(1, tier.id), Some(Cancel::Backlog));
    // Decided once: no duplicate cancel, and nothing started meanwhile.
    assert_eq!(s.backlog_cancellation(1, tier.id), None);
    assert_eq!(s.running().map(|t| t.id).collect::<Vec<_>>(), [tier.id]);
    // The tier stays running until its own report. One file ended whole.
    s.file_ended(0, tier.id, work(0).id);
    assert!(s.finish(tier.id, End::Cancelled, [(work(0).id, Report::Accepted)]));
    assert_eq!(s.state(work(0).id).unwrap().1, Phase::Settled);
    for n in 1..3 {
        assert_eq!(s.state(work(n).id).unwrap().1, Phase::Queued, "requeued");
    }
    let edit = start(&mut s, 2);
    assert_eq!(
        (edit.kind, edit.files.clone()),
        (Kind::Edit, vec![work(9).id])
    );
    complete(&mut s, &edit);
    // The 20 s wait for quiet after the cut holds the backlog.
    assert!(matches!(
        s.step(19_999, |ask| Some(Grant::local(ask.want))),
        Step::Idle(Some(20_001))
    ));
    let again = start(&mut s, 20_001);
    assert_eq!(again.files, [work(1).id, work(2).id]);
}

#[test]
fn the_same_decision_as_step() {
    for owner in [true, false] {
        let mut s = Scheduler::new(Policy::new(1, 10, None));
        let tier = backlog(&mut s);
        s.enqueue(1, work(9), Origin::Edit);
        let cut = if owner {
            s.backlog_cancellation(1, tier.id)
        } else {
            match s.step(1, |_| None) {
                Step::Cancel(run, cause) if run == tier.id => Some(cause),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(cut, Some(Cancel::Backlog));
        assert!(matches!(s.step(1, |_| None), Step::Idle(_)));
    }
}

#[test]
fn hold_deadline_and_ended_membership_keep_the_tier() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let tier = backlog(&mut s);
    s.enqueue(1, work(9), Origin::Edit);
    s.hold_until(Some(5));
    assert_eq!(s.backlog_cancellation(4, tier.id), None);
    s.hold_until(None);
    for n in 0..3 {
        s.file_ended(0, tier.id, work(n).id);
    }
    assert_eq!(s.backlog_cancellation(5, tier.id), None, "every file ended");

    let mut s = Scheduler::new(Policy::new(1, 10, Some(1_000)));
    let tier = backlog(&mut s);
    s.enqueue(1, work(9), Origin::Edit);
    let deadline = tier.deadline.unwrap();
    assert_eq!(
        s.backlog_cancellation(deadline, tier.id),
        None,
        "timeout wins"
    );
    assert_eq!(
        s.backlog_cancellation(deadline - 1, tier.id),
        Some(Cancel::Backlog)
    );
}

#[test]
fn a_replaced_file_supersedes_and_another_lane_does_not_count() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let tier = backlog(&mut s);
    s.enqueue(
        1,
        Work::new(work(9).id, "k9".into(), 1, Lane(1)),
        Origin::Edit,
    );
    assert_eq!(s.backlog_cancellation(1, tier.id), None, "other lane");
    for n in 0..3 {
        s.enqueue(
            2,
            Work {
                key: format!("new{n}"),
                revision: 2,
                ..work(n)
            },
            Origin::Backlog,
        );
    }
    assert_eq!(s.backlog_cancellation(2, tier.id), Some(Cancel::Superseded));
}

#[test]
fn only_a_running_backlog_tier() {
    // Edit tier.
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, work(0), Origin::Edit);
    let edit = start(&mut s, 0);
    s.enqueue(1, work(1), Origin::Edit);
    assert_eq!(s.backlog_cancellation(1, edit.id), None);
    // A named batch's tier.
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, work(0), Origin::Backlog);
    s.promote(0, &[work(0).id], 100);
    let batch = start(&mut s, 0);
    assert_eq!(batch.kind, Kind::Batch);
    s.enqueue(1, work(1), Origin::Edit);
    assert_eq!(s.backlog_cancellation(1, batch.id), None);
    // The backlog's turn after four edit tiers.
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, work(9), Origin::Backlog);
    for n in 0..5 {
        s.enqueue(0, work(n), Origin::Edit);
    }
    for _ in 0..4 {
        let t = start(&mut s, 0);
        assert_eq!(t.kind, Kind::Edit);
        complete(&mut s, &t);
    }
    let turn = start(&mut s, 0);
    assert_eq!(turn.kind, Kind::Turn);
    assert_eq!(s.backlog_cancellation(0, turn.id), None);
    // A finished or unknown run.
    complete(&mut s, &turn);
    assert_eq!(s.backlog_cancellation(0, turn.id), None);
}
