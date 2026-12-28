//! 032-1079. A refused run that an edit had cut says nothing against its file:
//! it was the edit that moved the inputs. Only so many times in a row, for the
//! writes of a test look like edits too.
use squeal_scheduler::*;

fn work(path: u32, version: u64) -> Work {
    let id = FileId { project: 0, path };
    Work::new(id, format!("k{path}-{version}"), version, Lane(0))
}
const TEST: u32 = 0;
const EDIT: u32 = 9;

struct Bed {
    s: Scheduler,
    now: u64,
    version: u64,
}

/// How a run of the test ends without a result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum How {
    /// Its key moves, and then the run is cut for the edit.
    MovedThenCut,
    /// The run is cut before the new key is known.
    CutThenMoved,
    /// Its input moved and is back again: only the report tells.
    CutAtTheSameKey,
    /// It wrote its own input, and the run went to its end.
    Itself,
}
use How::*;
const CUTS: [How; 3] = [MovedThenCut, CutThenMoved, CutAtTheSameKey];

impl Bed {
    fn new() -> Self {
        let mut s = Scheduler::new(Policy::new(1, 10, None));
        s.enqueue(0, work(TEST, 1), Origin::CatchUp);
        Self {
            s,
            now: 0,
            version: 1,
        }
    }
    fn start(&mut self) -> Tier {
        // Past the 20 s after a cut, and before the shortest rest.
        self.now += 25_000;
        match self.s.step(self.now, |ask| Some(Grant::local(ask.want))) {
            Step::Start(t) => t,
            other => panic!("nothing starts: {other:?}"),
        }
    }
    fn move_key(&mut self) {
        self.s
            .enqueue(self.now, work(TEST, self.version), Origin::CatchUp);
    }
    /// One run, and whether the test rests after it.
    fn run(&mut self, how: How) -> bool {
        // One file beside it gets a result, so edits do not spare the run. One
        // is still open, so the run is cut and not superseded.
        for path in [1, 2] {
            self.s
                .enqueue(self.now, work(path, self.version), Origin::Backlog);
        }
        let run = self.start();
        assert!(run.files.contains(&work(TEST, 1).id), "{run:?}");
        let beside = work(1, 1).id;
        assert!(self.s.file_ended(self.now, run.id, beside), "{run:?}");
        self.version += 1;
        if [MovedThenCut, Itself].contains(&how) {
            self.move_key();
        }
        if how != Itself {
            let edit = work(EDIT, self.version);
            self.s.enqueue(self.now, edit, Origin::Edit);
            let cut = self.s.step(self.now, |_| None);
            assert_eq!(cut, Step::Cancel(run.id, Cancel::Backlog));
        }
        if how == CutThenMoved {
            self.move_key();
        }
        let id = work(TEST, 1).id;
        let told = self.s.rests_if_refused(run.id, id);
        let end = match how {
            Itself => End::Completed,
            _ => End::Cancelled,
        };
        let reports = [(id, Report::Unstable), (beside, Report::Accepted)];
        self.s.finish(run.id, end, reports);
        if how != Itself {
            let edit = self.start();
            let done = edit.files.iter().map(|&id| (id, Report::Accepted));
            self.s.finish(edit.id, End::Completed, done);
        }
        let rests = self.s.rests(id);
        assert_eq!(told.is_some(), rests, "{how:?}");
        rests
    }
    /// The run is cut and waits aside for the listing after the edit's own part,
    /// which finds that the key has moved (032-1076).
    fn run_aside(&mut self) -> bool {
        self.s
            .enqueue(self.now, work(1, self.version), Origin::Backlog);
        let run = self.start();
        assert!(run.files.contains(&work(TEST, 1).id) && run.files.len() == 2);
        self.s.file_ended(self.now, run.id, work(1, 1).id);
        self.version += 1;
        assert!(self.s.edit_comes(self.now, run.id, Lane(0)));
        self.s.wait_aside(run.id);
        let edit = work(EDIT, self.version);
        let aside = self.s.set_aside(|id| id == edit.id);
        self.s.enqueue(self.now, edit, Origin::Edit);
        let edit = self.start();
        let done = [(work(EDIT, 1).id, Report::Accepted)];
        assert!(self.s.finish(edit.id, End::Completed, done));
        self.s.take_back(aside);
        self.move_key();
        let reports = [
            (work(TEST, 1).id, Report::Unstable),
            (work(1, 1).id, Report::Accepted),
        ];
        assert!(self.s.finish(run.id, End::Cancelled, reports));
        self.s.rests(work(TEST, 1).id)
    }
    /// After how many of these runs the test rests.
    fn until_rest(&mut self, how: impl Fn(usize) -> How) -> usize {
        1 + (0..20).position(|n| self.run(how(n))).expect("no rest")
    }
}

#[test]
fn a_run_that_an_edit_cut_does_not_count() {
    for how in CUTS {
        let mut bed = Bed::new();
        for _ in 0..6 {
            assert!(!bed.run(how), "{how:?}");
        }
        // With a result all begins again.
        let run = bed.start();
        let done = run.files.iter().map(|&id| (id, Report::Accepted));
        bed.s.finish(run.id, End::Completed, done);
        bed.version += 1;
        bed.move_key();
        assert_eq!(bed.until_rest(|_| how), 9, "{how:?}");
    }
}

#[test]
fn a_cut_run_that_waited_aside_does_not_count_either() {
    let mut bed = Bed::new();
    assert_eq!((1..20).find(|_| bed.run_aside()), Some(9));
}

#[test]
fn a_test_that_writes_its_own_input_still_comes_to_rest() {
    assert_eq!(Bed::new().until_rest(|_| Itself), 3);
    // Its write looks like an edit each time, or each second time.
    for how in CUTS {
        assert_eq!(Bed::new().until_rest(|_| how), 9, "{how:?}");
        let turns = |n: usize| if n.is_multiple_of(2) { how } else { Itself };
        assert_eq!(Bed::new().until_rest(turns), 6, "{how:?}");
    }
}

#[test]
fn two_tests_that_write_each_others_input_come_to_rest() {
    for cut in [false, true] {
        let mut s = Scheduler::new(Policy::new(1, 10, None));
        let both = [work(0, 1).id, work(1, 1).id];
        for path in [0, 1] {
            s.enqueue(0, work(path, 1), Origin::CatchUp);
        }
        let mut runs = 0;
        while !both.iter().all(|&id| s.rests(id)) {
            runs += 1;
            let now = runs * 25_000;
            let beside = work(2, 1).id;
            s.enqueue(now, work(2, runs), Origin::Backlog);
            assert!(runs < 20, "no rest");
            let Step::Start(run) = s.step(now, |ask| Some(Grant::local(ask.want))) else {
                panic!("nothing starts");
            };
            assert_eq!(run.files.len(), 3);
            assert!(s.file_ended(now, run.id, beside));
            // The one has written, and then the other.
            s.enqueue(now, work(1, runs + 1), Origin::CatchUp);
            if cut {
                assert!(s.edit_comes(now, run.id, Lane(0)));
            }
            s.enqueue(now, work(0, runs + 1), Origin::CatchUp);
            let end = [End::Completed, End::Cancelled][usize::from(cut)];
            let refused = both.map(|id| (id, Report::Unstable));
            let reports = refused.into_iter().chain([(beside, Report::Accepted)]);
            s.finish(run.id, end, reports);
        }
        assert_eq!(runs, if cut { 9 } else { 3 });
    }
}

#[test]
fn a_run_with_no_other_file_left_counts() {
    // A test that writes its own input looks so in each run of its own.
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let id = work(TEST, 1).id;
    s.enqueue(0, work(TEST, 1), Origin::CatchUp);
    for n in 1..=3 {
        assert!(!s.rests(id));
        let now = n * 25_000;
        let Step::Start(run) = s.step(now, |ask| Some(Grant::local(ask.want))) else {
            panic!("nothing starts");
        };
        s.enqueue(now, work(TEST, n + 1), Origin::CatchUp);
        let cut = s.step(now, |_| None);
        assert_eq!(cut, Step::Cancel(run.id, Cancel::Superseded));
        s.finish(run.id, End::Cancelled, [(id, Report::Unstable)]);
    }
    assert!(s.rests(id));
}
