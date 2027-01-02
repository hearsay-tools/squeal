//! 032-1415. A project whose global setup failed: one start for each change of
//! the files, as in the stable, and all of its files run once it works.
use squeal_scheduler::*;
use std::collections::BTreeSet;

#[path = "setup/two.rs"]
mod two;

const FAST: Option<u32> = None;

fn id(n: u32) -> FileId {
    FileId {
        project: n / 100,
        path: n,
    }
}
fn work(n: u32, group: Option<u32>) -> Work {
    let mut work = Work::new(id(n), format!("k{n}"), 1, Lane(0));
    work.group = group;
    work.duration_ms = Some(10);
    work
}
/// Runs of two files. Group 1 is at `edit`, 2 at `manual`.
fn scheduler() -> Scheduler {
    let mut s = Scheduler::new(Policy::new(2, 2, None));
    s.configure_group(1, Group::slow(Moment::Edit { quiet_ms: 0 }, 2));
    s.configure_group(2, Group::slow(Moment::Manual, 2));
    s.note_revision(0);
    s
}
fn next(s: &mut Scheduler, now: u64) -> Option<Tier> {
    match s.step(now, |ask| Some(Grant::local(ask.want))) {
        Step::Start(tier) => Some(tier),
        _ => None,
    }
}
fn project(n: u32) -> BTreeSet<u32> {
    [n].into()
}
fn fails(s: &mut Scheduler, t: &Tier) {
    s.note_setups(t.id, project(t.files[0].project), BTreeSet::new(), true);
    let unknown = t.files.iter().map(|&id| (id, Report::Unknown));
    assert!(s.finish(t.id, End::Cancelled, unknown));
}
fn passes(s: &mut Scheduler, t: &Tier, fresh: bool) {
    s.note_setups(t.id, BTreeSet::new(), project(t.files[0].project), fresh);
    let accepted = t.files.iter().map(|&id| (id, Report::Accepted));
    assert!(s.finish(t.id, End::Completed, accepted));
}
/// A change that may be the setup's own, or that is `repaired`, its input.
fn late(s: &mut Scheduler, now: u64, repaired: BTreeSet<u32>) {
    s.note_changes(now, false, repaired);
}
fn queued(s: &Scheduler) -> Vec<u32> {
    s.queued().map(|w| w.id.path).collect()
}

/// The rest of an edit waits for two quiet minutes, but who asks does not.
#[test]
fn a_file_that_somebody_asks_for_gets_its_start_at_once() {
    let mut s = scheduler();
    (0..2).for_each(|n| s.enqueue(0, work(n, FAST), Origin::Edit));
    (2..6).for_each(|n| s.enqueue(0, work(n, FAST), Origin::EditCatchUp));
    let tier = next(&mut s, 0).unwrap();
    fails(&mut s, &tier);
    assert!(s.held_by_setup().eq((0..6).map(id)));
    let mut again = work(4, FAST);
    again.forced = true;
    s.enqueue(1, again, Origin::Backlog);
    assert!(s.request(id(4), "k4"));
    assert_eq!(next(&mut s, 1).expect("a start").files, [id(4)]);
}

#[test]
fn a_broken_setup_starts_once_for_each_change() {
    let mut s = scheduler();
    (0..6).for_each(|n| s.enqueue(0, work(n, FAST), Origin::Edit));
    for round in 1..4 {
        let now = round * 300_000;
        let tier = next(&mut s, now).expect("one start");
        fails(&mut s, &tier);
        assert_eq!(next(&mut s, now), None);
        assert_eq!(next(&mut s, now + 250_000), None);
        assert!(s.held_by_setup().eq((0..6).map(id)));
        for n in 0..6 {
            // No run of its own was refused: who asks for it gets a start.
            assert!(!s.rests(id(n)));
            s.wait_for_edit(id(n));
            assert_eq!(s.state(id(n)).unwrap().1, Phase::Unknown);
        }
        // An edit that moves no key.
        s.note_revision(now + 260_000);
        assert_eq!(queued(&s), [0, 1, 2, 3, 4, 5]);
    }
}

/// As in stable: what changes during a start that fails waits for the next edit.
#[test]
fn a_change_during_a_start_that_fails_is_no_reason() {
    for worked in [false, true] {
        let mut s = scheduler();
        s.enqueue(0, work(0, FAST), Origin::Edit);
        if worked {
            let tier = next(&mut s, 1).unwrap();
            passes(&mut s, &tier, false);
            let mut edited = work(0, FAST);
            edited.key = "new".into();
            s.note_revision(1);
            s.enqueue(1, edited, Origin::Edit);
        }
        for now in [10, 20] {
            let tier = next(&mut s, now).expect("an edit");
            if !worked {
                s.note_revision(now + 1);
            }
            fails(&mut s, &tier);
            assert_eq!(queued(&s), Vec::<u32>::new());
            s.note_revision(now + 2);
        }
    }
}

/// An edit of the setup's own inputs always gets a start, however many there were.
#[test]
fn a_repair_during_any_start_gets_a_start() {
    for (before, worked) in (0..4).zip([false, true, false, true]) {
        let mut s = scheduler();
        if worked {
            s.enqueue(0, work(9, FAST), Origin::Edit);
            let tier = next(&mut s, 0).unwrap();
            passes(&mut s, &tier, false);
        }
        (0..4).for_each(|n| s.enqueue(0, work(n, FAST), Origin::Edit));
        for now in (1..).take(before) {
            let tier = next(&mut s, now * 10).expect("a start");
            s.note_changes(now * 10 + 1, true, project(0));
            assert_eq!(queued(&s).len(), 2, "not beside the open one");
            fails(&mut s, &tier);
        }
        let tier = next(&mut s, 100).expect("a start");
        s.note_revision(101);
        s.note_changes(102, true, project(0));
        s.note_revision(103);
        fails(&mut s, &tier);
        let tier = next(&mut s, 110).expect("the repair");
        passes(&mut s, &tier, false);
        assert_eq!(queued(&s), [2, 3]);
    }
}

/// While the setup of another project is on its way to fail, too.
#[test]
fn a_repair_starts_beside_another_broken_setup() {
    let mut s = scheduler();
    s.enqueue(0, work(0, FAST), Origin::Edit);
    let tier = next(&mut s, 1).unwrap();
    fails(&mut s, &tier);
    s.enqueue(2, work(100, Some(1)), Origin::Edit);
    next(&mut s, 2).unwrap();
    s.note_changes(3, true, project(0));
    assert_eq!(queued(&s), [0]);
}

/// A setup that writes its own input. Nothing tells it from somebody's repair.
#[test]
fn a_setup_that_writes_its_own_input_ends() {
    let mut s = scheduler();
    s.enqueue(0, work(0, FAST), Origin::Edit);
    let round = |s: &mut Scheduler, from: u64| {
        let mut starts = 0;
        for now in from..from + 50 {
            if let Some(tier) = next(s, now) {
                starts += 1;
                fails(s, &tier);
                late(s, now, project(0));
            }
        }
        starts
    };
    assert_eq!(round(&mut s, 0), 5);
    s.note_revision(60);
    assert_eq!(round(&mut s, 100), 5);
    assert!(s.request(id(0), "k0"));
    assert_eq!(round(&mut s, 200), 5);
}

/// A long run holds up no broken one. Its setup worked, or it has none.
#[test]
fn a_change_during_a_run_that_works_frees_the_files_at_once() {
    let mut s = scheduler();
    s.enqueue(0, work(101, Some(1)), Origin::Edit);
    let tier = next(&mut s, 0).unwrap();
    s.note_setups(tier.id, BTreeSet::new(), BTreeSet::new(), true);
    assert!(s.finish(tier.id, End::Completed, [(id(101), Report::Accepted)]));
    s.enqueue(0, work(0, FAST), Origin::Edit);
    let tier = next(&mut s, 1).unwrap();
    fails(&mut s, &tier);
    s.enqueue(2, work(102, Some(1)), Origin::Edit);
    let long = next(&mut s, 2).unwrap();
    assert_eq!(long.files, [id(102)]);
    s.note_revision(3);
    assert_eq!(queued(&s), [0]);
}

/// The engine hears of what a broken setup wrote only after its end.
#[test]
fn what_a_broken_setup_wrote_does_not_start_it_for_ever() {
    let mut s = scheduler();
    (0..4).for_each(|n| s.enqueue(0, work(n, FAST), Origin::Edit));
    for round in 1..4 {
        let mut starts = 0;
        for now in round * 100..round * 100 + 50 {
            if let Some(tier) = next(&mut s, now) {
                starts += 1;
                fails(&mut s, &tier);
                late(&mut s, now, BTreeSet::new());
            }
        }
        assert_eq!(starts, 1);
        s.note_revision(round * 100 + 60);
        assert_eq!(queued(&s), [0, 1, 2, 3]);
    }
}

/// A file whose inputs have not changed since its pass has nothing to run.
#[test]
fn a_pass_stays_when_the_setup_fails_for_another_file() {
    let mut s = scheduler();
    (0..4).for_each(|n| s.enqueue(0, work(n, FAST), Origin::Edit));
    for now in 1..3 {
        let tier = next(&mut s, now).unwrap();
        passes(&mut s, &tier, false);
    }
    let mut edited = work(0, FAST);
    (edited.key, edited.revision) = ("new".into(), 2);
    s.enqueue(4, edited, Origin::Edit);
    let tier = next(&mut s, 5).unwrap();
    fails(&mut s, &tier);
    let settled = |s: &Scheduler| (1..4).all(|n| s.state(id(n)).unwrap().1 == Phase::Settled);
    assert!(settled(&s));
    s.note_revision(6);
    assert!(settled(&s));
    assert_eq!(queued(&s), [0]);
}

#[test]
fn another_project_goes_on() {
    let mut s = scheduler();
    (0..4).for_each(|n| s.enqueue(0, work(n, FAST), Origin::Edit));
    s.enqueue(0, work(100, FAST), Origin::Edit);
    let tier = next(&mut s, 1).unwrap();
    fails(&mut s, &tier);
    assert_eq!(queued(&s), [100]);
}

#[test]
fn a_setup_that_starts_brings_the_files_back() {
    let mut s = scheduler();
    (0..4).for_each(|n| s.enqueue(0, work(n, FAST), Origin::Edit));
    let tier = next(&mut s, 1).unwrap();
    fails(&mut s, &tier);
    // Somebody asks for one file, as `squeal status --wait <file>` does.
    assert!(s.request(id(3), "k3"));
    let tier = next(&mut s, 2).unwrap();
    assert_eq!(tier.files, [id(3)]);
    passes(&mut s, &tier, false);
    assert_eq!(queued(&s), [0, 1, 2]);
}

#[test]
fn a_failed_check_holds_up_the_other_checks_and_no_test_outside_them() {
    let mut s = scheduler();
    (0..4).for_each(|n| s.enqueue(0, work(n, Some(1)), Origin::Edit));
    (4..6).for_each(|n| s.enqueue(0, work(n, Some(2)), Origin::Edit));
    let tier = next(&mut s, 1).unwrap();
    s.enqueue(1, work(6, FAST), Origin::CatchUp);
    fails(&mut s, &tier);
    assert_eq!(queued(&s), [6]);
    // The process of the other tests may have started long ago.
    let tier = next(&mut s, 2).unwrap();
    passes(&mut s, &tier, false);
    assert_eq!(queued(&s), Vec::<u32>::new());
    // A check at `manual` only waits again. Nobody asks for it.
    s.note_revision(3);
    assert_eq!(queued(&s), [0, 1, 2, 3, 4, 5]);
    let tier = next(&mut s, 4).unwrap();
    assert_eq!(tier.files, [id(0), id(1)]);
    passes(&mut s, &tier, true);
    let tier = next(&mut s, 5).unwrap();
    passes(&mut s, &tier, false);
    assert_eq!(next(&mut s, 6), None);
    assert_eq!(queued(&s), [4, 5]);
}

#[test]
fn a_new_process_of_one_check_brings_back_every_file() {
    let mut s = scheduler();
    (0..2).for_each(|n| s.enqueue(0, work(n, Some(1)), Origin::Edit));
    s.enqueue(0, work(4, Some(2)), Origin::Edit);
    let tier = next(&mut s, 1).unwrap();
    fails(&mut s, &tier);
    assert!(s.held_by_setup().eq([0, 1, 4].map(id)));
    assert!(s.request(id(4), "k4"));
    let tier = next(&mut s, 2).unwrap();
    assert_eq!(tier.files, [id(4)]);
    passes(&mut s, &tier, true);
    assert_eq!(queued(&s), [0, 1]);
}

/// Its key moved, by an install for example, which is no change of the files.
#[test]
fn a_file_with_a_new_key_waits_no_more() {
    let mut s = scheduler();
    (0..2).for_each(|n| s.enqueue(0, work(n, FAST), Origin::Edit));
    let tier = next(&mut s, 1).unwrap();
    fails(&mut s, &tier);
    let mut moved = work(0, FAST);
    (moved.key, moved.outside) = ("other".into(), true);
    s.enqueue(2, moved, Origin::Backlog);
    assert_eq!(queued(&s), [0]);
}

/// The failure that a second look checks stands meanwhile.
#[test]
fn a_second_look_keeps_the_result_it_looks_at() {
    let mut s = scheduler();
    s.enqueue(0, work(0, FAST), Origin::Edit);
    let tier = next(&mut s, 1).unwrap();
    let mut look = work(1, FAST);
    (look.forced, look.second) = (true, true);
    s.enqueue(1, look, Origin::Backlog);
    fails(&mut s, &tier);
    assert!(s.looks_again(id(1)));
    assert!(s.held_by_setup().eq([id(0)]));
    assert_eq!(queued(&s), Vec::<u32>::new());
}
