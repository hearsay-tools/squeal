//! A named wait's source readers only reorder fast work already queued
//! (spec 032 D15, 011 C15). No group authority, no enqueue, no stale key.
use squeal_scheduler::*;

fn file(path: u32) -> Work {
    let mut w = Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0));
    w.duration_ms = Some(10);
    w
}
fn grouped(path: u32) -> Work {
    Work {
        group: Some(1),
        lane: Lane(1),
        ..file(path)
    }
}
fn scheduler(moment: Moment) -> Scheduler {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.configure_group(1, Group::slow(moment, 2));
    s
}
fn step(s: &mut Scheduler, now: u64) -> Step {
    s.step(now, |ask| Some(Grant::local(ask.want)))
}

#[test]
fn moves_up_only_queued_fast_work_at_its_key() {
    let mut s = scheduler(Moment::Manual);
    for i in 0..3 {
        s.enqueue(0, file(i), Origin::CatchUp);
    }
    // Unseen, re-keyed and later files are not moved and not remembered.
    let unseen = file(9).id;
    let moved = s.move_up(&[(file(2).id, "k2"), (file(1).id, "old"), (unseen, "k9")]);
    assert_eq!(moved, 1);
    let Step::Start(t) = step(&mut s, 0) else {
        panic!("expected a tier")
    };
    assert_eq!(
        (t.kind, t.files.as_slice()),
        (Kind::Batch, &[file(2).id][..])
    );
    s.enqueue(1, file(9), Origin::Backlog);
    assert!(s.state(unseen).is_some_and(|(_, p)| p == Phase::Queued));
    s.finish(t.id, End::Completed, [(file(2).id, Report::Accepted)]);
    let Step::Start(next) = step(&mut s, 2) else {
        panic!("expected a tier")
    };
    assert_ne!(next.kind, Kind::Batch, "an unseen file joined a batch");
}

#[test]
fn a_group_reader_is_never_started_or_opened_by_a_move_up() {
    for moment in [Moment::Manual, Moment::Commit, Moment::Pause, Moment::Stop] {
        let mut s = scheduler(moment);
        s.enqueue(0, grouped(0), Origin::Backlog);
        let id = grouped(0).id;
        assert!(s.awaits_moment(id));
        assert_eq!(s.move_up(&[(id, "k0")]), 0);
        assert!(s.awaits_moment(id), "{moment:?}");
        assert!(!matches!(step(&mut s, 0), Step::Start(_)), "{moment:?}");
        // Only an explicit request opens it, and then a wait may hold it.
        assert!(s.request(id, "k0"));
        assert!(!s.awaits_moment(id));
    }
}

#[test]
fn an_edit_moment_group_and_fast_work_do_not_await_a_moment() {
    let mut s = scheduler(Moment::Edit { quiet_ms: 0 });
    s.enqueue(0, grouped(0), Origin::Backlog);
    s.enqueue(0, file(1), Origin::Backlog);
    assert!(!s.awaits_moment(grouped(0).id));
    assert!(!s.awaits_moment(file(1).id));
    let mut s = scheduler(Moment::Commit);
    s.enqueue(0, grouped(0), Origin::Backlog);
    s.ask_commit(grouped(0).id, "k0");
    assert!(!s.awaits_moment(grouped(0).id));
}
