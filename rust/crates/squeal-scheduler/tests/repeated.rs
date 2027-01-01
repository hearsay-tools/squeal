//! 032-1136. A refusal at unchanged inputs must not keep starting a runner.
use squeal_scheduler::*;

const ID: FileId = FileId {
    project: 0,
    path: 0,
};
fn step(s: &mut Scheduler, now: u64) -> Step {
    s.step(now, |ask| Some(Grant::local(ask.want)))
}

#[test]
fn one_hour_of_the_same_refusal() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, Work::new(ID, "k".into(), 1, Lane(0)), Origin::Edit);
    let mut now = 0;
    let mut starts = vec![];
    while now < 3_600_000 {
        match step(&mut s, now) {
            Step::Start(t) => {
                starts.push(now);
                assert!(s.finish(
                    t.id,
                    End::Completed,
                    [(ID, Report::Refused(RestCause::ChangedInputs))]
                ));
                now += 1_000;
            }
            Step::Idle(Some(at)) => now = at,
            Step::Idle(None) => break,
            step => panic!("{step:?}"),
        }
    }
    assert_eq!(starts, [0, 1000, 2000, 33000]);
    assert_eq!(step(&mut s, 3_600_000), Step::Idle(Some(3_634_000)));
    let mut now = 3_634_000;
    for hours in [2, 4, 8, 16, 24, 24] {
        let Step::Start(t) = step(&mut s, now) else {
            panic!("missing retry at {now}")
        };
        assert!(s.finish(
            t.id,
            End::Completed,
            [(ID, Report::Refused(RestCause::ChangedInputs))]
        ));
        now += 1_000;
        let then = now + hours * 3_600_000;
        assert_eq!(step(&mut s, now), Step::Idle(Some(then)));
        assert_eq!(step(&mut s, then - 1), Step::Idle(Some(then)));
        now = then;
    }
    assert!(s.rests(ID));
}

/// 032-1360. The runner that refused is gone: one run, and the old rest if that
/// is refused too.
#[test]
fn another_runner_gets_one_run_of_each_resting_file() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, Work::new(ID, "k".into(), 1, Lane(0)), Origin::Edit);
    let refused = |s: &mut Scheduler, now: u64| {
        let Step::Start(t) = step(s, now) else {
            panic!("no start at {now}")
        };
        let report = Report::Refused(RestCause::ChangedInputs);
        assert!(s.finish(t.id, End::Completed, [(ID, report)]));
    };
    for now in 0..3 {
        refused(&mut s, now);
    }
    assert!(s.rests(ID) && matches!(step(&mut s, 3), Step::Idle(Some(30_003))));
    s.try_again();
    refused(&mut s, 4);
    assert!(s.rests(ID) && matches!(step(&mut s, 5), Step::Idle(Some(30_005))));
}

#[test]
fn a_new_cause_gets_its_own_settling_run_and_a_new_key_starts_over() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(0, Work::new(ID, "k".into(), 1, Lane(0)), Origin::Edit);
    for (now, cause) in [
        (0, RestCause::NewReads),
        (1, RestCause::NewReads),
        (2, RestCause::NewReads),
        (30_002, RestCause::LeftFiles),
        (90_002, RestCause::LeftFiles),
    ] {
        let Step::Start(t) = step(&mut s, now) else {
            panic!("expected a start at {now}")
        };
        assert!(s.finish(t.id, End::Completed, [(ID, Report::Refused(cause))]));
        if now == 2 || now == 30_002 {
            assert!(matches!(step(&mut s, now), Step::Idle(Some(_))));
        }
    }
    assert_eq!(step(&mut s, 90_002), Step::Idle(Some(3_690_002)));
    s.enqueue(
        90_003,
        Work::new(ID, "new".into(), 2, Lane(0)),
        Origin::Edit,
    );
    let Step::Start(t) = step(&mut s, 90_003) else {
        panic!("edit did not wake the file")
    };
    assert_eq!(s.rests_if_refused(t.id, ID), None);
}

#[test]
fn a_late_retry_belongs_to_its_key_and_cause() {
    for (new_key, cause, wait) in [
        (false, RestCause::ChangedInputs, 7_200_000),
        (false, RestCause::NewReads, 120_000),
        (true, RestCause::ChangedInputs, 120_000),
    ] {
        let mut s = Scheduler::new(Policy::new(1, 10, None));
        let work = Work::new(ID, "k".into(), 1, Lane(0));
        s.enqueue(0, work.clone(), Origin::Edit);
        for now in [0, 1, 2, 30_002] {
            let Step::Start(t) = step(&mut s, now) else {
                panic!("start at {now}")
            };
            assert!(s.finish(
                t.id,
                End::Completed,
                [(ID, Report::Refused(RestCause::ChangedInputs))]
            ));
            if now == 2 {
                assert_eq!(step(&mut s, now), Step::Idle(Some(30_002)));
            }
        }
        assert_eq!(step(&mut s, 30_002), Step::Idle(Some(3_630_002)));
        let now = if new_key {
            // A linked folder moves during the rest. Carry the ordinary
            // refusal count, but never the previous key's long backoff.
            let mut next = Work::new(ID, "linked".into(), 2, Lane(0));
            next.outside = true;
            s.enqueue(30_003, next, Origin::Edit);
            assert_eq!(step(&mut s, 30_003), Step::Idle(Some(90_003)));
            90_003
        } else {
            // Re-enqueue the same key after its rest ends but before a grant.
            s.hold_until(Some(3_630_003));
            assert_eq!(step(&mut s, 3_630_002), Step::Idle(Some(3_630_003)));
            s.enqueue(3_630_002, work, Origin::Edit);
            3_630_003
        };
        let Step::Start(t) = step(&mut s, now) else {
            panic!("retry at {now}")
        };
        assert!(s.finish(t.id, End::Completed, [(ID, Report::Refused(cause))]));
        assert_eq!(step(&mut s, now), Step::Idle(Some(now + wait)));
    }
}
