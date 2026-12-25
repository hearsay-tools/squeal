//! 032-696: the queue of the files that wait beside a first part.
use squeal_scheduler::*;

fn file(path: u32) -> Work {
    Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0))
}
fn step(s: &mut Scheduler, now: u64) -> Step {
    s.step(now, |ask| Some(Grant::local(ask.want)))
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    match step(s, now) {
        Step::Start(t) => t,
        other => panic!("expected a tier: {other:?}"),
    }
}
fn paths(t: &Tier) -> Vec<u32> {
    t.files.iter().map(|f| f.path).collect()
}
fn queued(s: &Scheduler) -> Vec<u32> {
    s.queued().map(|w| w.id.path).collect()
}

#[test]
fn only_what_stays_runs_and_the_rest_keeps_its_place() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    for n in 0..4 {
        s.enqueue(0, file(n), Origin::Edit);
    }
    // Somebody waits for the last one, so it is the next.
    s.promote(0, &[file(3).id], 1000);
    let aside = s.set_aside(|id| id.path == 1);
    assert_eq!(
        aside.owed().map(|w| w.id.path).collect::<Vec<_>>(),
        [0, 2, 3]
    );
    let t = start(&mut s, 1);
    assert_eq!(paths(&t), [1]);
    s.finish(t.id, End::Completed, [(t.files[0], Report::Accepted)]);
    assert!(matches!(step(&mut s, 2), Step::Idle(_)));
    s.take_back(aside);
    assert_eq!(queued(&s), [0, 2, 3]);
    assert_eq!(paths(&start(&mut s, 3)), [3]);
}

#[test]
fn an_open_run_stays_and_what_was_decided_meanwhile_too() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, file(0), Origin::Edit);
    let t = start(&mut s, 0);
    s.enqueue(0, file(1), Origin::Edit);
    let aside = s.set_aside(|_| false);
    assert!(s.state(t.files[0]).is_some());
    assert!(s.state(file(1).id).is_none());
    let new = Work {
        key: "new".into(),
        ..file(1)
    };
    s.enqueue(1, new, Origin::Edit);
    s.finish(t.id, End::Completed, [(t.files[0], Report::Accepted)]);
    s.take_back(aside);
    assert_eq!(s.state(file(1).id).unwrap().0.key, "new");
}

#[test]
fn a_file_that_rests_still_rests() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, file(0), Origin::Edit);
    while !s.rests(file(0).id) {
        let t = start(&mut s, 0);
        s.finish(t.id, End::Completed, [(t.files[0], Report::Unstable)]);
    }
    let Step::Idle(Some(end)) = step(&mut s, 0) else {
        panic!("no end")
    };
    let aside = s.set_aside(|_| false);
    assert_eq!(aside.owed().count(), 1);
    assert_eq!(step(&mut s, 1), Step::Idle(None));
    s.take_back(aside);
    assert!(s.rests(file(0).id));
    assert_eq!(step(&mut s, 1), Step::Idle(Some(end)));
    assert_eq!(paths(&start(&mut s, end)), [0]);
}

/// A slow group may be put off for 50 ms. A first part is no new budget.
#[test]
fn a_group_that_was_put_off_is_not_put_off_anew() {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    s.configure_group(
        1,
        Group {
            max_defer_ms: Some(50),
            ..Group::slow(Moment::Edit { quiet_ms: 0 }, 2)
        },
    );
    s.set_overloaded(1, true);
    let slow = Work {
        group: Some(1),
        lane: Lane(1),
        ..file(0)
    };
    s.enqueue(0, slow, Origin::Edit);
    assert_eq!(step(&mut s, 0), Step::Idle(Some(50)));
    assert_eq!(step(&mut s, 40), Step::Idle(Some(50)));
    let aside = s.set_aside(|_| false);
    assert_eq!(step(&mut s, 41), Step::Idle(None));
    s.take_back(aside);
    assert_eq!(step(&mut s, 45), Step::Idle(Some(55)));
    assert_eq!(paths(&start(&mut s, 55)), [0]);
}
