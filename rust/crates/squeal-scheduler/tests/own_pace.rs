//! 032-1324. A test that stays refused since it writes what it reads moves its key
//! with every run. At rest that alone must not run it every ten minutes for ever.
use squeal_scheduler::*;

const ID: FileId = FileId {
    project: 0,
    path: 0,
};
const OWN: RestCause = RestCause::OwnWrites(1);
const HOUR: u64 = 3_600_000;

struct Test {
    s: Scheduler,
    now: u64,
    version: u64,
}

fn step(s: &mut Scheduler, now: u64) -> Step {
    s.step(now, |ask| Some(Grant::local(ask.want)))
}

impl Test {
    fn new() -> Self {
        let mut t = Self {
            s: Scheduler::new(Policy::new(1, 10, None)),
            now: 0,
            version: 0,
        };
        t.moved(|_| (), Origin::Edit);
        t
    }

    fn moved(&mut self, how: impl Fn(&mut Work), origin: Origin) {
        self.version += 1;
        let mut work = Work::new(ID, format!("k{}", self.version), self.version, Lane(0));
        how(&mut work);
        self.s.enqueue(self.now, work, origin);
    }

    fn start(&mut self) -> RunId {
        match step(&mut self.s, self.now) {
            Step::Start(t) => t.id,
            step => panic!("no run at {}: {step:?}", self.now),
        }
    }

    /// One run whose own writes move its key, and the wait after it.
    fn run(&mut self, report: Report, during: impl Fn(&mut Self)) -> u64 {
        let run = self.start();
        self.now += 1;
        self.moved(|w| w.by_run = true, Origin::Backlog);
        during(self);
        // What the message says must be what happens.
        let said = self.s.rests_if_refused(run, ID);
        assert!(self.s.finish(run, End::Completed, [(ID, report)]));
        let wait = match step(&mut self.s, self.now) {
            Step::Idle(Some(at)) => at - self.now,
            Step::Start(t) => {
                // Undo nothing: the next run of the first three.
                assert!(self.s.finish(t.id, End::NotStarted, []));
                0
            }
            step => panic!("{step:?}"),
        };
        if let (Some(said), Report::Refused(cause)) = (said, report) {
            let cause = said.itself.then_some(cause);
            let told = match said.previous.after(cause) {
                Retry::Hours(_, hours) => u64::from(hours) * HOUR,
                _ => said.wait_ms.unwrap(),
            };
            assert_eq!(told, wait, "the message names another time");
        }
        self.now += wait;
        wait
    }

    fn own(&mut self) -> u64 {
        self.run(Report::Refused(OWN), |_| ())
    }
}

#[test]
fn own_writes_alone_go_on_to_the_hours() {
    let mut t = Test::new();
    let waits: Vec<_> = (0..10).map(|_| t.own()).collect();
    let hours = [1, 2, 4, 8, 16, 24, 24].map(|h| h * HOUR);
    assert_eq!(waits[..3], [0, 0, 30_000]);
    assert_eq!(waits[3..], hours);
}

/// Each of them starts the short row again, or goes on with it.
#[test]
fn any_other_move_has_the_short_row() {
    type Moved = fn(&mut Test);
    let edit: Moved = |t| t.moved(|_| (), Origin::Edit);
    let edited: Moved = |t| t.moved(|w| w.edited = true, Origin::Edit);
    let install: Moved = |t| t.moved(|_| (), Origin::Backlog);
    let linked: Moved = |t| t.moved(|w| w.outside = true, Origin::Backlog);
    for other in [edit, edited, install, linked] {
        // During a run, before or after its own writes: no hours after it.
        for first in [false, true] {
            let mut t = Test::new();
            for _ in 0..5 {
                t.own();
            }
            if first {
                let run = t.start();
                other(&mut t);
                t.moved(|w| w.by_run = true, Origin::Backlog);
                assert!(t.s.finish(run, End::Completed, [(ID, Report::Refused(OWN))]));
                let Step::Idle(Some(at)) = step(&mut t.s, t.now) else {
                    // A cut or an edit: it runs at once.
                    continue;
                };
                assert!(at - t.now <= 600_000);
            } else {
                assert!(t.run(Report::Refused(OWN), other) <= 600_000);
            }
        }
        // During the rest.
        let mut t = Test::new();
        for _ in 0..3 {
            t.own();
        }
        let wait = t.own();
        t.now -= wait - 1;
        other(&mut t);
        match step(&mut t.s, t.now) {
            Step::Idle(Some(at)) => assert!(at - t.now <= 600_000, "{}", at - t.now),
            Step::Start(_) => (),
            step => panic!("{step:?}"),
        }
    }
}

#[test]
fn another_reason_or_none_has_the_short_row() {
    for other in [
        Report::Refused(RestCause::OwnWrites(2)),
        Report::Refused(RestCause::ChangedInputs),
        Report::Unstable,
        Report::Unknown,
    ] {
        let mut t = Test::new();
        for _ in 0..5 {
            t.own();
        }
        assert!(t.run(other, |_| ()) <= 600_000, "{other:?}");
        // What came before it is forgotten.
        assert!(t.own() <= 600_000, "{other:?}");
        assert_eq!(t.own(), HOUR, "{other:?}");
    }
}

#[test]
fn a_request_runs_it_at_once_and_starts_over() {
    let mut t = Test::new();
    for _ in 0..3 {
        t.own();
    }
    let wait = t.own();
    assert_eq!(wait, HOUR);
    t.now -= wait - 1;
    t.moved(|w| w.forced = true, Origin::Edit);
    assert_eq!([t.own(), t.own(), t.own(), t.own()], [0, 0, 30_000, HOUR]);
}
