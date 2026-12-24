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
fn remote(mut w: Work) -> Work {
    w.placement = Placement::Remote(None);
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
fn remote_slots_fill_up_and_make_way_for_an_edit() {
    let mut s = scheduler();
    for n in 0..5 {
        s.enqueue(0, remote(slot(n, n % 2 + 1)), Origin::Backlog);
    }
    let slots = [start(&mut s, 0), start(&mut s, 0)];
    assert!(
        slots
            .iter()
            .all(|t| t.allocation == Allocation::Remote(None))
    );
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

/// This machine runs one backlog slot of a lane at a time, and none beside an
/// edit's tier. An edit does not wait for the slot.
#[test]
fn a_local_lane_has_one_slot() {
    let mut s = scheduler();
    for n in 0..4 {
        s.enqueue(0, slot(n, n % 2 + 1), Origin::Backlog);
    }
    let first = start(&mut s, 0);
    assert_eq!(first.allocation, Allocation::Local(1));
    idle(&mut s, 0);
    s.enqueue(1, slot(9, 1), Origin::Edit);
    let edit = start(&mut s, 1);
    assert_eq!((edit.kind, edit.files), (Kind::Edit, vec![work(9).id]));
    s.finish(first.id, End::Lost, []);
    idle(&mut s, 2);
    s.finish(edit.id, End::Lost, []);
    assert_eq!(start(&mut s, 3).kind, Kind::Backlog);
    idle(&mut s, 3);
    // Another local lane has a slot of its own.
    let mut other = slot(10, 3);
    other.lane = Lane(2);
    s.enqueue(4, other, Origin::Backlog);
    assert_eq!(start(&mut s, 4).files, [work(10).id]);
}

/// One lane with a project on each side: the local one still has one slot.
#[test]
fn remote_slots_do_not_open_a_second_local_one() {
    let mut s = Scheduler::new(Policy::new(4, 4, None));
    for n in 0..4 {
        let w = slot(n, n % 2 + 1);
        let w = if n % 2 == 0 { remote(w) } else { w };
        s.enqueue(0, w, Origin::Backlog);
    }
    let mut open = [start(&mut s, 0), start(&mut s, 0), start(&mut s, 0)];
    idle(&mut s, 0);
    open.sort_by_key(|t| t.files[0]);
    let local = open.map(|t| matches!(t.allocation, Allocation::Local(_)));
    assert_eq!(local, [false, true, false]);
}

/// The remote machine is lost beside a local run that started normally.
#[test]
fn slots_that_come_back_wait_for_the_local_one() {
    let mut s = Scheduler::new(Policy::new(4, 4, None));
    s.enqueue(0, slot(0, 2), Origin::Backlog);
    for n in 1..4 {
        s.enqueue(0, remote(slot(n, 1)), Origin::Backlog);
    }
    let open = [0; 4].map(|_| start(&mut s, 0));
    let (local, sent): (Vec<_>, _) = open
        .into_iter()
        .partition(|t| t.allocation == Allocation::Local(1));
    assert_eq!((local.len(), sent.len()), (1, 3));
    for tier in &sent {
        assert!(s.finish(tier.id, End::Returned, []));
        assert!(!s.finish(tier.id, End::Returned, []), "settled once");
    }
    assert_eq!(s.queued().count(), 3);
    // The machine is there again and may refuse them again: they stay here.
    let back = |s: &mut Scheduler| {
        s.refresh_routes(|_| (Placement::Remote(None), Placement::Remote(None)));
    };
    back(&mut s);
    idle(&mut s, 1);
    // An edit does not wait, and its new key can go there again.
    let mut edited = slot(3, 1);
    (edited.key, edited.revision) = ("new".into(), 2);
    s.enqueue(2, edited, Origin::Edit);
    back(&mut s);
    let there = s
        .queued()
        .filter(|w| w.placement != Placement::Local)
        .map(|w| w.id);
    assert_eq!(there.collect::<Vec<_>>(), [work(3).id]);
    let edit = start(&mut s, 2);
    assert_eq!((edit.kind, &edit.files), (Kind::Edit, &vec![work(3).id]));
    s.finish(edit.id, End::Completed, [(work(3).id, Report::Accepted)]);
    idle(&mut s, 3);
    let mut last = local[0].id;
    for n in 1..3 {
        s.finish(last, End::Completed, [(work(0).id, Report::Accepted)]);
        back(&mut s);
        let tier = start(&mut s, 4);
        assert_eq!(tier.files, [work(n).id]);
        assert_eq!(tier.allocation, Allocation::Local(1));
        idle(&mut s, 4);
        s.finish(tier.id, End::Completed, [(work(n).id, Report::Accepted)]);
        last = tier.id;
    }
    assert_eq!(s.queued().count(), 0);
}

#[test]
fn a_host_that_runs_alone_holds_back_its_part_only() {
    let mut s = scheduler();
    let alone = |n, part| {
        let mut w = slot(n, part);
        w.alone = true;
        w
    };
    s.enqueue(0, alone(0, 0), Origin::Backlog);
    assert_eq!(start(&mut s, 0).files, [work(0).id]);
    s.enqueue(1, alone(1, 0), Origin::Edit);
    idle(&mut s, 1);
    s.enqueue(1, alone(2, 1), Origin::Edit);
    assert_eq!(start(&mut s, 1).files, [work(2).id]);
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

/// `run --all` asks for a slow file while the backlog runs. On this machine it
/// waits for the fast run; a remote machine takes both, as the stable does.
#[test]
fn a_requested_slow_file_waits_for_a_local_backlog_run_only() {
    for (fast_away, slow_away) in [(false, false), (true, false), (false, true), (true, true)] {
        let place = |w, away| if away { remote(w) } else { w };
        let mut s = scheduler();
        s.configure_group(0, Group::slow(Moment::Edit { quiet_ms: 0 }, 1));
        let mut slow = place(work(9), slow_away);
        slow.group = Some(0);
        let (id, key) = (slow.id, slow.key.clone());
        s.enqueue(0, place(slot(0, 1), fast_away), Origin::Backlog);
        s.enqueue(0, slow, Origin::Backlog);
        let fast = start(&mut s, 0);
        assert_eq!(fast.kind, Kind::Backlog);
        s.request(id, &key);
        if !fast_away && !slow_away {
            idle(&mut s, 0);
            s.finish(fast.id, End::Completed, [(work(0).id, Report::Accepted)]);
        }
        assert_eq!(start(&mut s, 1).kind, Kind::Slow, "{fast_away} {slow_away}");
    }
}

/// `run --all` asks for every group's files at once. This machine runs one
/// group's tier at a time, a remote machine does not wait for it.
#[test]
fn asked_groups_take_turns_on_this_machine_only() {
    let mut s = scheduler();
    for group in 1..4 {
        s.configure_group(group, Group::slow(Moment::Manual, 1));
        let w = work(group);
        let w = if group == 3 { remote(w) } else { w };
        let w = Work {
            group: Some(group),
            lane: Lane(group),
            ..w
        };
        s.enqueue(0, w.clone(), Origin::Backlog);
        assert!(s.request(w.id, &w.key));
    }
    let first = start(&mut s, 0);
    assert_eq!(first.files, [work(1).id]);
    let sent = start(&mut s, 0);
    assert_eq!(sent.files, [work(3).id]);
    assert_eq!(sent.allocation, Allocation::Remote(None));
    idle(&mut s, 0);
    s.finish(first.id, End::Completed, [(work(1).id, Report::Accepted)]);
    // The remote tier is still open and holds nothing here.
    assert_eq!(start(&mut s, 1).files, [work(2).id]);
}
