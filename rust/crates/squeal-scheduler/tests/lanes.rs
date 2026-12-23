//! 032-551: what runs at once in one worktree. Lanes run side by side; a
//! lane whose runner cannot cancel fills slots with its backlog.
use squeal_scheduler::*;

const LANE: Lane = Lane(1);

fn work(n: u32) -> Work {
    let id = FileId {
        project: 0,
        path: n,
    };
    Work::new(id, n.to_string(), 1, Lane(0))
}
fn slot(n: u32, part: u32) -> Work {
    let mut w = work(n);
    (w.lane, w.part, w.slot) = (LANE, part, Some(1));
    w
}
fn scheduler() -> Scheduler {
    Scheduler::new(Policy::new(2, 4, None))
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    match s.step(now, |ask| Some(Grant::local(ask.want))) {
        Step::Start(tier) => tier,
        other => panic!("{other:?}"),
    }
}
fn idle(s: &mut Scheduler, now: u64) {
    let step = s.step(now, |ask| Some(Grant::local(ask.want)));
    assert!(matches!(step, Step::Idle(_)), "{step:?}");
}

#[test]
fn an_edit_does_not_wait_for_another_lane() {
    let mut s = scheduler();
    s.enqueue(0, work(0), Origin::Edit);
    let long = start(&mut s, 0);
    s.enqueue(1, slot(1, 1), Origin::Edit);
    assert_eq!(start(&mut s, 1).files, [work(1).id]);
    // Its own lane is still one tier at a time.
    s.enqueue(1, work(2), Origin::Edit);
    idle(&mut s, 1);
    s.finish(long.id, End::Completed, [(work(0).id, Report::Accepted)]);
    assert_eq!(start(&mut s, 2).files, [work(2).id]);
}

#[test]
fn one_tier_holds_files_of_one_part() {
    let mut s = scheduler();
    for n in 0..4 {
        s.enqueue(0, slot(n, n % 2 + 1), Origin::Edit);
    }
    let first = start(&mut s, 0);
    assert_eq!(first.files, [work(0).id, work(2).id]);
    // The other project shares the lane, so its edit is the next tier.
    idle(&mut s, 0);
    s.finish(first.id, End::Lost, []);
    assert_eq!(start(&mut s, 1).files, [work(1).id, work(3).id]);
}

#[test]
fn slots_fill_up_and_make_way_for_an_edit() {
    let mut s = scheduler();
    for n in 0..5 {
        s.enqueue(0, slot(n, n % 2 + 1), Origin::Backlog);
    }
    let slots = [start(&mut s, 0), start(&mut s, 0)];
    idle(&mut s, 0);
    for n in 5..8 {
        s.enqueue(1, slot(n, 1), Origin::Edit);
    }
    let edit = start(&mut s, 1);
    assert_eq!((edit.kind, edit.files.len()), (Kind::Edit, 2));
    // A free slot stays empty while an edit is due.
    s.finish(slots[0].id, End::Lost, []);
    idle(&mut s, 2);
    s.finish(edit.id, End::Lost, []);
    let edit = start(&mut s, 3);
    assert_eq!(edit.files, [work(7).id]);
    // None is due now, so the slot is taken beside the edit's tier.
    assert_eq!(start(&mut s, 3).kind, Kind::Backlog);
    idle(&mut s, 3);
}

#[test]
fn a_host_that_runs_alone_holds_back_its_part_only() {
    let mut s = scheduler();
    for n in 0..4 {
        let mut w = slot(n, n % 2);
        w.alone = true;
        s.enqueue(0, w, Origin::Backlog);
    }
    assert_eq!(start(&mut s, 0).files, [work(0).id]);
    assert_eq!(start(&mut s, 0).files, [work(1).id]);
    let mut w = slot(9, 0);
    w.alone = true;
    s.enqueue(1, w, Origin::Edit);
    idle(&mut s, 1);
}

#[test]
fn a_group_tier_does_not_hold_its_runners_fast_lane() {
    let mut s = scheduler();
    s.configure_group(0, Group::slow(Moment::Edit { quiet_ms: 0 }, 1));
    let mut slow = work(0);
    slow.group = Some(0);
    s.enqueue(0, slow, Origin::Edit);
    assert_eq!(start(&mut s, 0).kind, Kind::Slow);
    s.enqueue(1, work(1), Origin::Edit);
    let edit = start(&mut s, 1);
    assert_eq!(edit.kind, Kind::Edit);
    assert!(!s.is_beside(edit.id));
}
