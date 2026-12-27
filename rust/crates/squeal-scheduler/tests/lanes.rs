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

/// 032-602: here too a lane fills its slots, an edit's tier runs beside them
/// and no slot opens while an edit is due.
#[test]
fn local_slots_fill_up_and_make_way_for_an_edit() {
    let mut s = scheduler();
    for n in 0..5 {
        s.enqueue(0, slot(n, n % 2 + 1), Origin::Backlog);
    }
    let slots = [start(&mut s, 0), start(&mut s, 0)];
    assert!(slots.iter().all(|t| t.allocation == Allocation::Local(1)));
    idle(&mut s, 0);
    for n in 5..8 {
        s.enqueue(1, slot(n, 1), Origin::Edit);
    }
    let edit = start(&mut s, 1);
    assert_eq!((edit.kind, edit.files.len()), (Kind::Edit, 2));
    s.finish(slots[0].id, End::Lost, []);
    idle(&mut s, 2);
    s.finish(edit.id, End::Lost, []);
    let edit = start(&mut s, 3);
    assert_eq!(edit.files, [work(7).id]);
    assert_eq!(start(&mut s, 3).kind, Kind::Backlog);
    idle(&mut s, 3);
}

/// `runner.tierSize` bounds the background runs of each slot runner, as in the
/// stable: node:test with one file in a run, Jest and pytest with some. With 1,
/// a run starts when the one before has ended.
#[test]
fn tier_size_bounds_the_background_runs_of_a_runner() {
    for (size, files) in [(1, 1), (1, 3), (3, 1), (3, 3)] {
        let mut s = Scheduler::new(Policy::new(size, 4, None));
        for n in 0..30 {
            let mut w = slot(n, 1);
            w.slot = Some(files);
            s.enqueue(0, w, Origin::Backlog);
        }
        let runs: Vec<_> = (0..size).map(|_| start(&mut s, 0)).collect();
        assert!(runs.iter().all(|t| t.files.len() == files), "{size}");
        idle(&mut s, 0);
        s.answered(runs[0].id);
        s.finish(runs[0].id, End::Completed, []);
        start(&mut s, 1);
        idle(&mut s, 1);
    }
}

/// The pool decides how many: a slot it refuses does not start.
#[test]
fn a_local_slot_needs_a_grant_of_its_own() {
    let mut s = Scheduler::new(Policy::new(4, 4, None));
    for n in 0..4 {
        s.enqueue(0, slot(n, 1), Origin::Backlog);
    }
    let first = start(&mut s, 0);
    let mut asked = 0;
    let refused = s.step(0, |ask| {
        assert_eq!((ask.want, ask.least), (1, 1));
        asked += 1;
        None
    });
    assert!(matches!(refused, Step::Idle(_)), "{refused:?}");
    assert!(asked > 0);
    let second = start(&mut s, 0);
    assert_ne!(first.files, second.files);
    s.enqueue(1, slot(9, 1), Origin::Edit);
    let step = s.step(1, |_| panic!("an edit asks for nothing"));
    assert!(matches!(step, Step::Start(t) if t.kind == Kind::Edit));
}

/// A group that somebody asked for has no grant, so it runs here alone: it
/// waits for every slot, and none opens meanwhile or before the next group.
#[test]
fn an_asked_group_waits_for_all_local_slots_and_runs_alone() {
    let mut s = Scheduler::new(Policy::new(3, 4, None));
    for g in 0..2 {
        s.configure_group(g, Group::slow(Moment::Manual, 1));
    }
    for n in 0..5 {
        s.enqueue(0, slot(n, 1), Origin::Backlog);
    }
    let slots = [0; 3].map(|_| start(&mut s, 0));
    for (n, g) in [(20, 0), (21, 1)] {
        let mut w = slot(n, 1);
        (w.group, w.lane) = (Some(g), Lane(10 + g));
        s.enqueue(1, w.clone(), Origin::Backlog);
        assert!(s.request(w.id, &w.key));
    }
    for (at, tier) in slots.iter().enumerate() {
        idle(&mut s, 2);
        assert_eq!(s.queued().count(), 4, "after {at} ended slots");
        s.finish(tier.id, End::Completed, [(tier.files[0], Report::Accepted)]);
    }
    let group = start(&mut s, 3);
    assert_eq!(group.kind, Kind::Slow);
    idle(&mut s, 3);
    s.finish(
        group.id,
        End::Completed,
        [(group.files[0], Report::Accepted)],
    );
    assert_eq!(start(&mut s, 4).kind, Kind::Slow);
    // Nothing more is asked for, so the backlog goes on beside the last one.
    assert_eq!(start(&mut s, 4).kind, Kind::Backlog);
    assert_eq!(start(&mut s, 4).kind, Kind::Backlog);
    idle(&mut s, 4);
}

/// One lane with a project on each side: the slots of both count together.
#[test]
fn remote_and_local_slots_share_one_limit() {
    let mut s = Scheduler::new(Policy::new(3, 4, None));
    for n in 0..5 {
        let w = slot(n, n % 2 + 1);
        let w = if n % 2 == 0 { remote(w) } else { w };
        s.enqueue(0, w, Origin::Backlog);
    }
    let mut open = [0; 3].map(|_| start(&mut s, 0));
    idle(&mut s, 0);
    open.sort_by_key(|t| t.files[0]);
    let local = open.map(|t| matches!(t.allocation, Allocation::Local(_)));
    assert_eq!(local, [false, true, false]);
}

/// The remote machine is lost beside a local run that started normally.
#[test]
fn slots_that_come_back_ask_for_a_place_here() {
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
    // The others each ask for a place here, beside the local run.
    for n in 1..3 {
        back(&mut s);
        let refused = s.step(3, |_| None);
        assert!(matches!(refused, Step::Idle(_)), "{refused:?}");
        let tier = start(&mut s, 3);
        assert_eq!(tier.files, [work(n).id]);
        assert_eq!(tier.allocation, Allocation::Local(1));
        s.finish(tier.id, End::Completed, [(work(n).id, Report::Accepted)]);
    }
    s.finish(edit.id, End::Completed, [(work(3).id, Report::Accepted)]);
    s.finish(
        local[0].id,
        End::Completed,
        [(work(0).id, Report::Accepted)],
    );
    assert_eq!(s.queued().count(), 0);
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

/// 032-602. The processes of an ended run are gone before its result is saved.
/// Its place goes to the next file, but its own file stays taken.
#[test]
fn an_ended_slot_gives_its_place_to_the_next_file() {
    let mut s = scheduler();
    for n in 0..40 {
        s.enqueue(0, slot(n, 1), Origin::Backlog);
    }
    let runs = [start(&mut s, 0), start(&mut s, 0)];
    idle(&mut s, 0);
    assert!(s.answered(runs[0].id));
    // Its file changed meanwhile: not a second run before the first is saved.
    let mut again = slot(0, 1);
    (again.key, again.revision) = ("new".into(), 2);
    s.enqueue(1, again, Origin::Backlog);
    let third = start(&mut s, 1);
    assert_eq!(third.files, [work(2).id]);
    idle(&mut s, 1);
    // So many results wait that the next file waits for a save, whatever is
    // free.
    assert!(s.answered(runs[1].id));
    assert!(s.answered(third.id));
    for _ in 3..s.unsaved_limit() {
        let next = start(&mut s, 2);
        assert!(s.answered(next.id));
    }
    idle(&mut s, 2);
    s.finish(runs[0].id, End::Completed, [(work(0).id, Report::Accepted)]);
    assert_ne!(start(&mut s, 3).files, third.files);
}

/// 032-1034. Runs that have ended wait for others only while more are to come,
/// and while no edit is due. Named files go on in the slots like all others:
/// their wait has its answer when the last of them has ended.
#[test]
fn slots_go_on_while_only_background_files_wait() {
    let mut s = scheduler();
    assert!(!s.slots_go_on(0));
    for n in 0..4 {
        s.enqueue(0, slot(n, 1), Origin::Backlog);
    }
    let run = start(&mut s, 0);
    assert!(s.slots_go_on(0));
    s.hold_until(Some(5));
    assert!(!s.slots_go_on(4) && s.slots_go_on(5));
    s.hold_until(None);
    assert!(!s.edit_is_due(6));
    s.enqueue(6, slot(9, 1), Origin::Edit);
    assert!(!s.slots_go_on(6) && s.edit_is_due(6));
    s.forget(work(9).id);
    assert!(s.slots_go_on(7) && !s.is_edit(run.id));
    let batches = |s: &Scheduler| s.batches_of(run.id).collect::<Vec<_>>();
    assert!(batches(&s).is_empty() && s.batches_that_go_on(&[]).is_empty());
    s.promote(7, &[run.files[0], work(2).id], 100);
    assert!(s.slots_go_on(7));
    let batch = batches(&s);
    assert_eq!(batch.len(), 1);
    // The other file of this wait is queued, runs and has ended.
    assert_eq!(s.batches_that_go_on(&[run.id]), batch);
    let last = start(&mut s, 7);
    assert_eq!(last.files, [work(2).id]);
    assert_eq!(s.batches_that_go_on(&[run.id]), batch);
    assert!(s.batches_that_go_on(&[run.id, last.id]).is_empty());
    // A named file without a slot has its own way.
    s.enqueue(8, work(20), Origin::Backlog);
    s.promote(8, &[work(20).id], 100);
    assert!(!s.slots_go_on(8));
}

/// Only a slot gives its place back at its end.
#[test]
fn an_edit_keeps_its_place_until_it_is_saved() {
    let mut s = scheduler();
    s.enqueue(0, slot(0, 1), Origin::Edit);
    let edit = start(&mut s, 0);
    assert!(!s.answered(edit.id));
}

/// New settings make a new scheduler while a run of the old one can still wait
/// for its save. With the same id, its end would be the end of a new run.
#[test]
fn a_scheduler_that_takes_over_gives_no_id_twice() {
    let mut old = scheduler();
    old.enqueue(0, slot(0, 1), Origin::Backlog);
    let ended = start(&mut old, 0);
    let mut s = scheduler();
    s.number_after(&old);
    s.enqueue(1, slot(1, 1), Origin::Backlog);
    let new = start(&mut s, 1);
    assert!(new.id > ended.id);
    assert!(!s.finish(ended.id, End::Completed, []));
    assert!(s.running().any(|t| t.id == new.id));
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

/// 032-1034. A wait for a folder of a large project: its files fill the slots
/// again and again, before all others. As an edit's runs each would wait for
/// the save of the one before.
#[test]
fn many_named_files_go_first_and_in_the_slots() {
    let mut s = scheduler();
    for n in 0..20 {
        s.enqueue(0, slot(n, 1), Origin::Backlog);
    }
    let named: Vec<_> = (10..19).map(|n| work(n).id).collect();
    s.promote(1, &named, 1_000);
    let mut ran = vec![];
    for _ in 0..6 {
        let runs = [start(&mut s, 1), start(&mut s, 1)];
        idle(&mut s, 1);
        assert!(s.slots_go_on(1) && !s.edit_is_due(1));
        for run in runs {
            assert_eq!((run.kind, run.files.len()), (Kind::Backlog, 1));
            // The next one starts before this one is saved.
            assert!(s.answered(run.id));
            ran.extend(run.files);
        }
    }
    ran[..9].sort();
    assert_eq!(ran[..9], named);
    assert!(ran[9..].iter().all(|id| !named.contains(id)));
}

/// For a few files, and for one of the many that a second wait names alone,
/// it is as before: the next run, whatever else is queued.
#[test]
fn few_named_files_run_like_an_edit() {
    let mut s = scheduler();
    for n in 0..20 {
        s.enqueue(0, slot(n, 1), Origin::Backlog);
    }
    let named: Vec<_> = (10..18).map(|n| work(n).id).collect();
    s.promote(1, &named, 1_000);
    let run = start(&mut s, 1);
    assert_eq!((run.kind, run.files.len()), (Kind::Edit, 2));

    let mut s = scheduler();
    for n in 0..20 {
        s.enqueue(0, slot(n, 1), Origin::Backlog);
    }
    let named: Vec<_> = (0..20).map(|n| (work(n).id, n.to_string())).collect();
    let named: Vec<_> = named.iter().map(|(id, key)| (*id, key.as_str())).collect();
    assert_eq!(s.move_up(&named), 20);
    let slots = [start(&mut s, 1), start(&mut s, 1)];
    assert!(slots.iter().all(|run| run.kind == Kind::Backlog));
    s.promote(2, &[work(15).id], 1_000);
    let run = start(&mut s, 2);
    assert_eq!((run.kind, run.files), (Kind::Edit, vec![work(15).id]));
}

/// An edit does not wait for the hundreds of files that somebody waits for by
/// name. Without a place for many files it came after the last one of them.
#[test]
fn an_edit_goes_before_many_named_files() {
    let mut s = scheduler();
    for n in 0..20 {
        s.enqueue(0, slot(n, 1), Origin::Backlog);
    }
    let named: Vec<_> = (0..20).map(|n| work(n).id).collect();
    s.promote(1, &named, 1_000);
    let first = start(&mut s, 1);
    s.enqueue(2, slot(30, 1), Origin::Edit);
    let results = first.files.iter().map(|id| (*id, Report::Accepted));
    s.finish(first.id, End::Completed, results);
    assert_eq!(start(&mut s, 2).files, [work(30).id]);
}
