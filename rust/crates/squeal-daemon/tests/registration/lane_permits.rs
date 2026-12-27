//! 032-381 r1: the lane's supersession against host admission, with a
//! scripted consumer whose passes start only when the test says so.
use super::super::permits::tests::Host;
use super::*;
use squeal_scheduler::capacity::{Notice, Purpose, Reply};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Each pass waits for `go`, asks for one backlog part, reports
/// `(generation, claimed)` and keeps no permit.
struct Probe {
    go: Receiver<()>,
    out: Sender<(u64, bool)>,
}
impl Consumer for Probe {
    fn run(&mut self, db: &Arc<Backend>, _: &Input) -> io::Result<Progress> {
        let _ = self.go.recv();
        let generation = db.generation();
        let permits = db.permits.as_ref().unwrap();
        let claimed = permits.backlog(generation).is_ok();
        let _ = self.out.send((generation, claimed));
        Ok(Progress::default())
    }
}

/// Asks for one wake 200 ms ahead. The clock goes back an hour meanwhile.
struct Sleeper(Sender<(u64, bool)>);
impl Consumer for Sleeper {
    fn run(&mut self, db: &Arc<Backend>, _: &Input) -> io::Result<Progress> {
        let first = lane::BACK.with_borrow(Vec::is_empty);
        let _ = self.0.send((db.generation(), first));
        if !first {
            return Ok(Progress::default());
        }
        lane::BACK.set(vec![0, 3_600_000]);
        Ok(Progress {
            wake_at: Some(epoch()? + 200),
            ..Default::default()
        })
    }
}

/// `(0, false)` for a rest, else a pass.
struct Rester(Sender<(u64, bool)>);
impl Consumer for Rester {
    fn run(&mut self, db: &Arc<Backend>, _: &Input) -> io::Result<Progress> {
        let _ = self.0.send((db.generation(), true));
        Ok(Progress::default())
    }
    fn rest(&mut self) {
        let _ = self.0.send((0, false));
    }
}

struct Fixture {
    host: Host,
    lane: Option<Lane>,
    go: Option<Sender<()>>,
    out: Receiver<(u64, bool)>,
    input: Arc<Input>,
    _admission: squeal_scheduler::capacity::Admission,
    _tmp: tempfile::TempDir,
}
impl Fixture {
    fn new() -> Self {
        Self::with(|go, out| Box::new(Probe { go, out }))
    }
    fn with(
        make: impl FnOnce(Receiver<()>, Sender<(u64, bool)>) -> Box<dyn Consumer> + Send + 'static,
    ) -> Self {
        let host = Host::new(2);
        let (admission, permits) = host.lint();
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .unwrap();
        crate::common::git(&root, &["init", "-q"]);
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = crate::writer::Writers::open(&scratch).unwrap();
        let env = squeal_worktree::WorktreeEnv::new(
            root.clone(),
            root.parent().unwrap().into(),
            root.parent().unwrap().into(),
            "/usr/bin/git".into(),
            None,
            Default::default(),
        )
        .unwrap();
        let input = Arc::new(Input {
            policy: Arc::new(squeal_policy::load_policy(&root)),
            env: Arc::new(env),
            format: squeal_keys::files::ObjectFormat::Sha1,
            revision: 0,
            head: None,
            files: Default::default(),
            scope: Default::default(),
            tests: vec![],
            names: Default::default(),
            listed: false,
            at: 0,
            releases: Default::default(),
            groups: Default::default(),
            promoted: Default::default(),
            named: Default::default(),
        });
        let permits = Arc::new(permits);
        let shared = Arc::new(Shared::default());
        let db = Backend {
            pids: Default::default(),
            kind: StoreKind::Lint,
            scratch,
            permits: Some(permits.clone()),
            id: "root".into(),
            writer: writers.writer(StoreKind::Lint),
            shared: shared.clone(),
            active: Default::default(),
            broken: Default::default(),
            bell: crate::bell::Bell::new().unwrap().0,
        };
        let (go, rx) = channel();
        let (tx, out) = channel();
        let join = thread::spawn(move || Arc::new(db).drive(make(rx, tx)));
        Self {
            host,
            lane: Some(Lane {
                shared,
                permits: Some(permits),
                join: Some(join),
            }),
            go: Some(go),
            out,
            input,
            _admission: admission,
            _tmp: tmp,
        }
    }
    fn lane(&self) -> &Lane {
        self.lane.as_ref().unwrap()
    }
    /// Start the waiting pass and read its outcome.
    fn pass(&self) -> (u64, bool) {
        self.go.as_ref().unwrap().send(()).unwrap();
        self.out.recv_timeout(Duration::from_secs(5)).unwrap()
    }
    /// Lint demands asked minus those that ended, in one poll.
    fn lint_notices(&mut self) -> Vec<Notice> {
        (self.host.poll().into_iter())
            .filter(
                |n| !matches!(n, Notice::Demand { purpose, .. } if *purpose != Purpose::Analysis),
            )
            .collect()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.go.take();
        self.lane.take();
    }
}

#[test]
fn a_clock_set_back_does_not_make_a_wake_later() {
    let f = Fixture::with(|_, out| Box::new(Sleeper(out)));
    f.lane().replace(Some(f.input.clone()));
    for first in [true, false] {
        let pass = f.out.recv_timeout(Duration::from_secs(5));
        assert_eq!(pass, Ok((1, first)));
    }
}

/// 032-552: many worktrees are quiet at a time, and each held its facts.
#[test]
fn a_quiet_lane_rests_at_once_and_after_each_pass() {
    let f = Fixture::with(|_, out| Box::new(Rester(out)));
    let next = || f.out.recv_timeout(Duration::from_secs(5));
    f.lane().quiet(false);
    f.lane().replace(Some(f.input.clone()));
    assert_eq!(next(), Ok((1, true)));
    f.lane().quiet(true);
    assert_eq!(next(), Ok((0, false)));
    f.lane().quiet(true);
    // A sibling's record still gives it a pass.
    f.lane().replace(Some(f.input.clone()));
    assert_eq!(next(), Ok((2, true)));
    assert_eq!(next(), Ok((0, false)));
    f.lane().quiet(false);
    f.lane().replace(Some(f.input.clone()));
    assert_eq!(next(), Ok((3, true)));
    f.lane().replace(Some(f.input.clone()));
    assert_eq!(next(), Ok((4, true)));
}

#[test]
fn a_replacement_withdraws_the_predecessors_stage_before_its_pass() {
    let mut f = Fixture::new();
    f.lane().replace(Some(f.input.clone()));
    assert_eq!(f.pass(), (1, false), "no answer yet");
    let (root, old) = f.host.demand();
    // A new input arrives; its pass has not reached its backlog part yet.
    f.lane().replace(Some(f.input.clone()));
    let now = f.host.now();
    assert_ne!(
        f.host.exchange.staged(now, root, old, 6, 1),
        Reply::Installed,
        "the predecessor's demand is gone"
    );
    assert_eq!(f.pass(), (2, false), "never the predecessor's stage");
    let notices = f.lint_notices();
    assert!(
        notices.contains(&Notice::Withdrawn {
            root,
            generation: old
        }),
        "{notices:?}"
    );
    assert!(
        (notices.iter())
            .any(|n| matches!(n, Notice::Demand { generation, .. } if *generation > old)),
        "a fresh demand for the new input: {notices:?}"
    );
    assert_eq!(f.host.capacity.usage(), Default::default());
}

#[test]
fn a_hold_during_a_pending_ask_leaves_no_demand_behind() {
    let mut f = Fixture::new();
    f.lane().replace(Some(f.input.clone()));
    // The hold lands while the pass waits inline for the host's answer.
    let lane = f.lane.take().unwrap();
    let go = f.go.take().unwrap();
    go.send(()).unwrap();
    thread::sleep(Duration::from_millis(35));
    lane.replace(None);
    assert_eq!(
        f.out.recv_timeout(Duration::from_secs(5)).unwrap(),
        (1, false)
    );
    let notices = f.lint_notices();
    let asked = (notices.iter())
        .filter(|n| matches!(n, Notice::Demand { .. }))
        .count();
    let ended = (notices.iter())
        .filter(|n| matches!(n, Notice::Withdrawn { .. }))
        .count();
    assert_eq!(asked, ended, "every demand ended: {notices:?}");
    assert!(!lane.permits.as_ref().unwrap().renewing(1));
    thread::sleep(Duration::from_millis(150));
    assert_eq!(f.lint_notices(), vec![], "nothing asks again");
    drop(go);
    drop(lane);
}

#[test]
fn a_stop_during_a_pending_ask_leaves_no_demand_behind() {
    let mut f = Fixture::new();
    f.lane().replace(Some(f.input.clone()));
    let lane = f.lane.take().unwrap();
    let go = f.go.take().unwrap();
    go.send(()).unwrap();
    thread::sleep(Duration::from_millis(35));
    lane.stop();
    assert_eq!(
        f.out.recv_timeout(Duration::from_secs(5)).unwrap(),
        (1, false)
    );
    let notices = f.lint_notices();
    let asked = (notices.iter())
        .filter(|n| matches!(n, Notice::Demand { .. }))
        .count();
    let ended = (notices.iter())
        .filter(|n| matches!(n, Notice::Withdrawn { .. }))
        .count();
    assert_eq!(asked, ended, "every demand ended: {notices:?}");
    drop(go);
    drop(lane);
    assert_eq!(f.lint_notices(), vec![]);
}

#[test]
fn a_same_generation_rerun_renews_without_a_new_demand() {
    let mut f = Fixture::new();
    f.lane().replace(Some(f.input.clone()));
    assert_eq!(f.pass(), (1, false));
    let (root, generation) = f.host.demand();
    let now = f.host.now();
    assert_eq!(
        f.host.exchange.staged(now, root, generation, 8, 1),
        Reply::Installed
    );
    // A slow machine can let the first demand lapse before the host sees one.
    let asked = f.host.exchange.stats().generations;
    // The idle renewal sees the stage and reruns the same generation.
    assert_eq!(f.pass(), (1, true), "the rerun claims its own stage");
    let notices = f.lint_notices();
    // Claimed and released between two polls: only the release remains.
    assert_eq!(notices, vec![Notice::Release { root, token: 8 }]);
    assert_eq!(f.host.capacity.usage(), Default::default());
    assert_eq!(f.host.exchange.stats().generations, asked);
}
