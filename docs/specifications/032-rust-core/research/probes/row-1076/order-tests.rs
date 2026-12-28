//! Independent public-interface checks for the bounded ordering repair.
use squeal_scheduler::*;
use std::collections::BTreeSet;

fn work(path: u32, revision: u64, priority: Priority) -> Work {
    let mut w = Work::new(FileId { project: 0, path }, format!("k{path}-{revision}"), revision, Lane(0));
    w.priority = priority;
    w.duration_ms = Some(if path < 3 { 40_000 } else { 100 });
    w
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    match s.step(now, |ask| Some(Grant::local(ask.want))) {
        Step::Start(t) => t,
        other => panic!("expected a start at {now}, got {other:?}"),
    }
}
fn complete(s: &mut Scheduler, t: &Tier) {
    assert!(s.finish(t.id, End::Completed, t.files.iter().map(|&id| (id, Report::Accepted))));
}
#[test]
fn a_failing_background_file_keeps_its_rank_after_start_and_cut() {
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    let failed = work(0, 1, Priority::Failing);
    s.enqueue(0, failed.clone(), Origin::CatchUp);
    s.enqueue(0, work(4, 1, Priority::Direct), Origin::CatchUp);
    let t = start(&mut s, 0);
    assert_eq!(t.files, [failed.id]);
    assert_eq!(s.state(failed.id).unwrap().0.priority, Priority::Failing);
    assert!(s.edit_comes(1, t.id, Lane(0)));
    assert!(s.finish(t.id, End::Cancelled, []));
    assert_eq!(s.state(failed.id).unwrap().0.priority, Priority::Failing);
}
#[test]
fn an_own_test_keeps_its_rank_and_is_not_cut_by_the_next_edit() {
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    let own = work(0, 1, Priority::Edited);
    s.enqueue(0, work(4, 1, Priority::Failing), Origin::CatchUp);
    s.enqueue(0, own.clone(), Origin::Edit);
    let t = start(&mut s, 0);
    assert_eq!(t.kind, Kind::Edit);
    assert_eq!(t.files, [own.id]);
    assert_eq!(s.state(own.id).unwrap().0.priority, Priority::Edited);
    assert!(!s.edit_comes(1, t.id, Lane(0)));
    complete(&mut s, &t);
}
#[test]
fn every_background_file_is_still_available_after_three_cuts() {
    let mut s = Scheduler::new(Policy::new(1, 3, None));
    for id in 0..9 {
        s.enqueue(0, work(id, 1, if id < 3 { Priority::Direct } else { Priority::Transitive }), Origin::CatchUp);
    }
    for round in 0..3 {
        let now = round * 60_000;
        let t = start(&mut s, now);
        assert!(s.edit_comes(now + 1, t.id, Lane(0)));
        assert!(s.finish(t.id, End::Cancelled, []));
        s.enqueue(now + 2, work(99, round + 2, Priority::Edited), Origin::Edit);
        let own = start(&mut s, now + 2);
        assert_eq!(own.files, [FileId { project: 0, path: 99 }]);
        complete(&mut s, &own);
    }
    let mut seen = BTreeSet::new();
    for n in 0..3 {
        let t = start(&mut s, 300_000 + n);
        for f in &t.files { assert!(seen.insert(f.path)); }
        complete(&mut s, &t);
    }
    assert_eq!(seen, (0..9).collect());
    assert!(s.queued().next().is_none());
}
