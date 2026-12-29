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
    let Step::Start(t) = step(&mut s, 3_634_000) else {
        panic!("missing last try")
    };
    assert!(s.finish(
        t.id,
        End::Completed,
        [(ID, Report::Refused(RestCause::ChangedInputs))]
    ));
    assert_eq!(step(&mut s, 3_635_000), Step::Idle(None));
    assert_eq!(step(&mut s, 86_400_000), Step::Idle(None));
    assert!(s.rests(ID));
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
