//! 032-354: what cuts a running backlog tier.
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
/// The cut this step decides, if any.
fn cut(s: &mut Scheduler, now: u64) -> Option<Cancel> {
    match s.step(now, |_| None) {
        Step::Cancel(_, cause) => Some(cause),
        _ => None,
    }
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
    assert_eq!(cut(&mut s, 1), None, "no demand yet");
    s.enqueue(1, work(9), Origin::Edit);
    assert_eq!(cut(&mut s, 1), Some(Cancel::Backlog));
    // Decided once: no duplicate cancel, and nothing started meanwhile.
    assert_eq!(cut(&mut s, 1), None);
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
fn hold_deadline_and_ended_membership_keep_the_tier() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let tier = backlog(&mut s);
    s.enqueue(1, work(9), Origin::Edit);
    s.hold_until(Some(5));
    assert_eq!(cut(&mut s, 4), None);
    s.hold_until(None);
    for n in 0..3 {
        s.file_ended(0, tier.id, work(n).id);
    }
    assert_eq!(cut(&mut s, 5), None, "every file ended");

    let mut s = Scheduler::new(Policy::new(1, 10, Some(1_000)));
    let tier = backlog(&mut s);
    s.enqueue(1, work(9), Origin::Edit);
    let deadline = tier.deadline.unwrap();
    assert_eq!(cut(&mut s, deadline), Some(Cancel::Timeout), "timeout wins");
}

#[test]
fn a_replaced_file_supersedes_and_another_lane_does_not_count() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let _ = backlog(&mut s);
    s.enqueue(
        1,
        Work::new(work(9).id, "k9".into(), 1, Lane(1)),
        Origin::Edit,
    );
    assert_eq!(cut(&mut s, 1), None, "other lane");
    for n in 0..3 {
        s.enqueue(
            2,
            Work {
                key: format!("new{n}"),
                revision: 2,
                ..work(n)
            },
            Origin::EditCatchUp,
        );
    }
    assert_eq!(cut(&mut s, 2), Some(Cancel::Superseded));
}

#[test]
fn only_a_running_backlog_tier() {
    // Edit tier.
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, work(0), Origin::Edit);
    let _ = start(&mut s, 0);
    s.enqueue(1, work(1), Origin::Edit);
    assert_eq!(cut(&mut s, 1), None);
    // A named batch's tier.
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, work(0), Origin::Backlog);
    s.promote(0, &[work(0).id], 100);
    let batch = start(&mut s, 0);
    assert_eq!(batch.kind, Kind::Batch);
    s.enqueue(1, work(1), Origin::Edit);
    assert_eq!(cut(&mut s, 1), None);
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
    assert_eq!(cut(&mut s, 0), None);
    // A finished or unknown run.
    complete(&mut s, &turn);
    assert_eq!(cut(&mut s, 0), None);
}

/// 032-574: a manual group's file waits in the lane, queued by an edit, asked
/// for by a named wait or neither. Only its group starts it, so cancelling the
/// run makes no room for it: the run was cut again at each start.
#[test]
fn a_waiting_group_file_does_not_cancel_or_cut_a_fast_run() {
    for case in 0..16 {
        let [named, early, away, edit] = [1, 2, 4, 8].map(|bit| case & bit != 0);
        let case = format!("named {named}, early {early}, away {away}, edit {edit}");
        let mut s = Scheduler::new(Policy::new(1, 10, None));
        s.configure_group(1, Group::slow(Moment::Manual, 1));
        let place = |mut w: Work| {
            if away {
                w.placement = Placement::Remote(None);
            }
            w
        };
        let mut manual = place(work(9));
        manual.group = Some(1);
        let queue = |s: &mut Scheduler| {
            s.enqueue(0, manual.clone(), Origin::Edit);
            if named {
                s.promote(0, &[manual.id], u64::MAX);
            }
        };
        if early {
            queue(&mut s);
        }
        let mut long = place(work(1));
        long.duration_ms = Some(100_000);
        s.enqueue(0, long, if edit { Origin::Edit } else { Origin::Backlog });
        let run = start(&mut s, 0);
        assert_eq!(run.files, [work(1).id], "{case}");
        if !early {
            queue(&mut s);
        }
        for now in [1, 1_000, 200_000] {
            assert_eq!(cut(&mut s, now), None, "{case}, at {now}");
        }
        complete(&mut s, &run);
        // The group's own request still starts it, and nothing else does.
        assert_eq!(cut(&mut s, 200_001), None);
        assert_eq!(s.running().count(), 0, "{case}");
        assert!(s.request(manual.id, &manual.key));
        let asked = start(&mut s, 200_002);
        assert_eq!((asked.kind, asked.files), (Kind::Slow, vec![manual.id]));
    }
}

#[test]
fn an_edit_cuts_the_backlog_tier_beside_waiting_group_files() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.configure_group(1, Group::slow(Moment::Manual, 1));
    let mut manual = work(9);
    manual.group = Some(1);
    s.enqueue(0, manual, Origin::Edit);
    backlog(&mut s);
    assert_eq!(cut(&mut s, 1), None);
    s.enqueue(1, work(5), Origin::Edit);
    assert_eq!(cut(&mut s, 1), Some(Cancel::Backlog));
}

/// The used-store check of beta.34: the files that changed before the start
/// are catch-up work, and the 140 files of a manual group are queued too.
#[test]
fn catch_up_beside_many_waiting_group_files_finishes_in_one_run() {
    let mut s = Scheduler::new(Policy::new(4, 32, None));
    s.configure_group(1, Group::slow(Moment::Manual, 1));
    for n in 0..32 {
        s.enqueue(0, work(n), Origin::CatchUp);
    }
    for n in 100..240 {
        let mut manual = work(n);
        manual.group = Some(1);
        s.enqueue(0, manual, Origin::Edit);
    }
    let run = start(&mut s, 0);
    assert_eq!((run.kind, run.files.len()), (Kind::Backlog, 32));
    for now in [1, 5_000, 28_000, 200_000] {
        assert_eq!(cut(&mut s, now), None, "at {now}");
    }
    complete(&mut s, &run);
    assert!(matches!(s.step(200_001, |_| None), Step::Idle(None)));
    assert!(s.queued().all(|w| w.group.is_some()));
}

/// 032-1109. Like stable's requeueFile: the unreported rest of a launched
/// group waits behind untouched ties, including after an edit's first part.
#[test]
fn a_cut_rotates_only_the_unfinished_backlog_ties() {
    for aside in [false, true] {
        let mut s = Scheduler::new(Policy::new(1, 3, None));
        for n in 0..7 {
            s.enqueue(0, work(n), Origin::Backlog);
        }
        let run = start(&mut s, 0);
        assert_eq!(run.files, [0, 1, 2].map(|n| work(n).id));
        assert!(s.edit_comes(1, run.id, Lane(0)));
        if aside {
            s.wait_aside(run.id);
            let rest = s.set_aside(|_| false);
            s.enqueue(2, work(9), Origin::Edit);
            let edit = start(&mut s, 2);
            assert_eq!(edit.files, [work(9).id]);
            complete(&mut s, &edit);
            s.take_back(rest);
        }
        assert!(s.finish(run.id, End::Cancelled, [(work(1).id, Report::Accepted)]));
        let fresh = start(&mut s, 30_000);
        assert_eq!(fresh.files, [3, 4, 5].map(|n| work(n).id));
        complete(&mut s, &fresh);
        let tail = start(&mut s, 30_001);
        assert_eq!(tail.files, [6, 0, 2].map(|n| work(n).id));
        complete(&mut s, &tail);
        assert_eq!(s.queued().count(), 0);
    }
}

#[test]
fn a_lost_offer_preserves_the_front_and_a_refusal_is_not_silence() {
    let mut s = Scheduler::new(Policy::new(1, 2, None));
    for n in 0..5 {
        s.enqueue(0, work(n), Origin::Backlog);
    }
    let offer = start(&mut s, 0);
    assert!(s.edit_comes(1, offer.id, Lane(0)));
    s.finish(offer.id, End::NotStarted, []);
    let run = start(&mut s, 30_000);
    assert_eq!(run.files, offer.files);
    assert!(s.edit_comes(30_001, run.id, Lane(0)));
    s.finish(run.id, End::Cancelled, [(work(0).id, Report::Unstable)]);
    assert_eq!(start(&mut s, 60_000).files, [work(0).id, work(2).id]);
}

#[test]
fn many_cuts_give_every_tie_a_turn_then_quiet_finishes_the_long_file() {
    let mut s = Scheduler::new(Policy::new(1, 2, None));
    for n in 0..8 {
        s.enqueue(0, work(n), Origin::Backlog);
    }
    for cycle in 0..24 {
        let now = cycle * 30_000;
        let run = start(&mut s, now);
        let first = (cycle % 4) as u32 * 2;
        assert_eq!(run.files, [work(first).id, work(first + 1).id]);
        assert!(s.edit_comes(now + 1, run.id, Lane(0)));
        s.finish(run.id, End::Cancelled, []);
        // Independent edits between runs reset the fruitless-run safeguard.
        s.note_revision(now + 2);
    }
    for _ in 0..4 {
        let run = start(&mut s, 750_000);
        complete(&mut s, &run);
    }
    assert!((0..8).all(|n| s.state(work(n).id).unwrap().1 == Phase::Settled));
}

#[test]
fn an_uncut_return_does_not_rotate() {
    let mut s = Scheduler::new(Policy::new(1, 2, None));
    for path in 0..5 {
        s.enqueue(0, work(path), Origin::Backlog);
    }
    let run = start(&mut s, 0);
    assert!(s.finish(run.id, End::Cancelled, []));
    assert_eq!(start(&mut s, 30_000).files, run.files);
}

#[test]
fn a_many_edit_keeps_its_front_after_a_cut() {
    let mut s = Scheduler::new(Policy::new(1, 4, None));
    for path in 0..8 {
        let mut w = work(path);
        w.many = true;
        w.duration_ms = Some(1);
        s.enqueue(0, w, Origin::Edit);
    }
    let run = start(&mut s, 0);
    assert_eq!(run.kind, Kind::Backlog);
    assert!(run.many);
    assert!(s.edit_comes(1, run.id, Lane(0)));
    assert!(s.finish(run.id, End::Cancelled, []));
    assert_eq!(start(&mut s, 30_000).files[0], run.files[0]);
}
