//! 032-910. Runs that are refused since names in the worktree itself moved.
use squeal_scheduler::*;
use std::sync::Arc;

const ID: FileId = FileId {
    project: 0,
    path: 0,
};

struct Root(Scheduler, u64);

impl Root {
    fn new() -> Self {
        let mut root = Self(Scheduler::new(Policy::new(4, 10, None)), 0);
        root.names("one");
        root
    }
    /// The names there move, and with them the key of each of these files.
    fn names(&mut self, names: &str) {
        self.key(names, "code", false);
    }
    fn key(&mut self, names: &str, bare: &str, edited: bool) {
        self.1 += 1;
        self.0.note_names(Some(&Arc::from(names)), self.1);
        let mut w = Work::new(ID, format!("{bare}+{names}"), self.1, Lane(0));
        (w.bare, w.edited) = (Some(bare.into()), edited);
        self.0.enqueue(0, w, Origin::Backlog);
    }
    fn step(&mut self, now: u64) -> Step {
        self.0.step(now, |ask| Some(Grant::local(ask.want)))
    }
    fn start(&mut self, now: u64) -> Tier {
        match self.step(now) {
            Step::Start(t) => t,
            other => panic!("{other:?}"),
        }
    }
    fn rests(&self) -> bool {
        self.0.state(ID).unwrap().1 == Phase::Unknown
    }
    /// A run during which a name comes and goes.
    fn refused(&mut self, now: u64, other: &str) -> Option<Resting> {
        let t = self.start(now);
        self.names(other);
        self.names("one");
        let told = self.0.rests_if_refused(t.id, ID);
        self.0
            .finish(t.id, End::Completed, [(ID, Report::Unstable)]);
        assert_eq!(told.is_some(), self.rests());
        told
    }
    /// Three of them, after which nothing runs at these names.
    fn gives_up(&mut self) {
        assert_eq!(self.refused(0, "two"), None);
        // Another test makes and removes one meanwhile: that is no edit.
        self.names("two");
        self.names("one");
        assert_eq!(self.refused(0, "three"), None);
        let told = self.refused(0, "two").unwrap();
        assert_eq!((told.runs, told.names), (3, true));
        for now in [0, 30_000, 10_000_000] {
            self.step(now);
            assert!(self.rests(), "{now}");
        }
    }
}

#[test]
fn a_name_that_comes_and_goes_gets_the_file_three_runs_and_no_more() {
    let mut root = Root::new();
    root.gives_up();
    // Others stand there now: one run, and after it again none.
    root.names("four");
    assert!(root.rests());
    let t = root.start(10_000_001);
    root.0
        .finish(t.id, End::Completed, [(ID, Report::Accepted)]);
    root.names("one");
    assert!(!root.rests(), "it has had a result, so this is an edit");
    root.gives_up();
}

#[test]
fn an_edit_or_an_ask_starts_the_row_again() {
    let mut root = Root::new();
    root.gives_up();
    // What it reads changed, then what it loads, then somebody asks.
    root.key("one", "data", false);
    assert!(!root.rests());
    root.names("one");
    root.gives_up();
    root.key("one", "code2", true);
    assert!(!root.rests());
    root.names("one");
    root.gives_up();
    assert!(root.0.request(ID, "code+one"));
    root.start(10_000_002);
}

/// While other runs are open, nobody knows whose names stand there.
#[test]
fn names_beside_an_open_run_do_not_wake_a_file_that_rests() {
    let mut root = Root::new();
    root.gives_up();
    let other = FileId {
        project: 0,
        path: 1,
    };
    let w = Work::new(other, "other".into(), root.1, Lane(0));
    root.0.enqueue(20_000_000, w, Origin::Edit);
    let t = root.start(20_000_000);
    root.names("five");
    root.step(30_000_000);
    assert!(root.rests());
    root.names("one");
    root.0
        .finish(t.id, End::Completed, [(other, Report::Accepted)]);
    root.step(40_000_000);
    assert!(root.rests());
}

/// The input of a file moved in one of the runs too: as without the names.
#[test]
fn a_run_that_another_input_refused_is_followed_by_a_growing_rest() {
    let mut root = Root::new();
    for n in 0..3 {
        let t = root.start(0);
        root.key("one", &format!("data{n}"), false);
        root.0
            .finish(t.id, End::Completed, [(ID, Report::Unstable)]);
    }
    assert!(root.rests());
    root.step(0);
    root.start(30_000);
}

/// 032-613. It waits for other names, and a linked folder outside changes.
#[test]
fn what_moves_outside_ends_the_wait_for_other_names() {
    let mut root = Root::new();
    root.gives_up();
    let mut w = Work::new(ID, "linked+one".into(), root.1, Lane(0));
    (w.bare, w.outside) = (Some("linked".into()), true);
    root.0.enqueue(20_000_000, w, Origin::Backlog);
    root.step(20_000_000);
    assert!(root.rests(), "the rest starts again");
    root.start(20_030_000);
}
