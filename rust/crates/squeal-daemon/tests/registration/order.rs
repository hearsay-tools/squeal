//! 032-353 daemon twin: a waiting root keeps its pool place across the watch's
//! timer-only reconcile and its journal ack, through both finish sites of the
//! owner loop. Owner clocks are injected; only host replies take wall time.
use super::{
    Driver, acknowledged,
    faults::fixture::{Repo, journal::PASS, wait},
};
use crate::journal::{Journal, Progress};
use squeal_scheduler::capacity::{Admission, Capacity};

// Field order is drop order: the journal stops its hosts before the repo goes.
struct Root {
    j: Journal,
    admission: Admission,
    driver: Driver,
    commits: usize,
    unready: usize,
    _repo: Repo,
}

impl Root {
    fn new(capacity: &Capacity, name: &str) -> Self {
        let repo = Repo::live(PASS, true);
        let j = repo.start(name);
        Self {
            j,
            admission: capacity.register().unwrap(),
            driver: Driver::default(),
            commits: 0,
            unready: 0,
            _repo: repo,
        }
    }

    /// One owner-loop iteration: the step's finish, then the journal poll
    /// and the observation after its commit, as `Owner::drive` does.
    fn turn(&mut self, now: u64) {
        if self.j.engine().pending().is_none() {
            self.j.sync_shared().unwrap();
        }
        let at = 1_000 + now as i64;
        self.driver
            .step_at(self.j.engine_mut(), now, at, &mut self.admission)
            .unwrap();
        let c = self.j.engine().control();
        assert!(c.problem.is_none(), "{:?}", self.j.engine().status());
        self.unready += usize::from(!c.ready);
        if let Progress::Committed(_) = self.j.poll(at).unwrap() {
            self.commits += 1;
            acknowledged(&mut self.admission, now, self.j.engine());
        }
    }

    fn running(&self) -> bool {
        self.j.engine().active_tier().is_some()
    }

    fn ready(&self) -> bool {
        let c = self.j.engine().control();
        c.ready && !c.running && self.j.engine().pending().is_none()
    }

    fn hold(&mut self, on: bool) {
        self.j.engine_mut().hold_until(on.then_some(u64::MAX));
    }
}

/// A holds the only slot; B then C wait at equal priority, renewing by real
/// denied offers through 29_985. Their interest runs to 30_235. Each watch's
/// first drain is a full pass and the next is 30 s later: B reconciles at
/// 30_000, C at 30_100 and A at 30_500.
fn waiting() -> (Capacity, Root, Root, Root) {
    let capacity = Capacity::new(1.try_into().unwrap(), 3.try_into().unwrap());
    let mut b = Root::new(&capacity, "b");
    b.hold(true);
    wait(|| {
        b.turn(0);
        b.ready()
    });
    let mut c = Root::new(&capacity, "c");
    c.hold(true);
    wait(|| {
        c.turn(100);
        c.ready()
    });
    let mut a = Root::new(&capacity, "a");
    wait(|| {
        a.turn(500);
        a.running()
    });
    assert_eq!(capacity.usage().local, 1);
    b.hold(false);
    b.turn(510);
    c.hold(false);
    c.turn(520);
    for now in (535..30_000).step_by(25) {
        b.turn(now);
        c.turn(now);
        assert!(!b.running() && !c.running(), "A still holds the slot");
    }
    (capacity, a, b, c)
}

/// A's result ack, through the journal, releases the slot.
fn release(capacity: &Capacity, a: &mut Root) {
    wait(|| {
        a.turn(30_010);
        !a.running()
    });
    assert_eq!(capacity.usage().local, 0);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_waiting_root_keeps_its_place_across_the_timer_reconcile_and_its_ack() {
    let (capacity, mut a, mut b, mut c) = waiting();
    // Only B's watch is due: the timer-only reconcile, its pass write and
    // the journal ack, then B is ready and asks again (denied: A holds).
    let (commits, unready) = (b.commits, b.unready);
    wait(|| {
        b.turn(30_000);
        b.unready > unready && b.commits > commits && b.ready()
    });
    b.turn(30_000);
    assert!(!b.running());
    c.turn(30_000);
    assert!(!c.running());
    release(&capacity, &mut a);
    // C retries first, but B is still the head waiter.
    c.turn(30_020);
    assert!(!c.running(), "C took B's place after B's timer reconcile");
    b.turn(30_030);
    assert!(b.running(), "{:?}", b.j.engine().status());
    assert_eq!(capacity.usage().local, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_planned_turn_without_an_ask_gives_the_place_up_at_once() {
    let (capacity, mut a, mut b, mut c) = waiting();
    // B's planner runs, ready, under a hold: no demand now. It must not
    // stall C until 30_235.
    b.hold(true);
    let unready = b.unready;
    b.turn(29_990);
    assert!(b.ready() && b.unready == unready);
    release(&capacity, &mut a);
    c.turn(30_020);
    assert!(c.running(), "an idle head blocked C");
    b.hold(false);
    b.turn(30_030);
    assert!(!b.running());
    assert_eq!(capacity.usage().local, 1);
}

/// 032-1034. While a hook or a command waits here, the engine lets no run that
/// has ended wait for others.
#[test]
#[ignore = "requires paired Node executables"]
fn the_engine_knows_that_somebody_waits() {
    let capacity = Capacity::new(1.try_into().unwrap(), 1.try_into().unwrap());
    let mut a = Root::new(&capacity, "a");
    a.turn(0);
    assert!(!a.j.engine().asked());
    let (reply, _answer) = std::sync::mpsc::sync_channel(1);
    let now = std::time::Instant::now();
    a.driver.askers.push_back(super::Call {
        command: super::Command::Refresh(false),
        asked: now,
        deadline: now + std::time::Duration::from_secs(60),
        project: false,
        names: vec![],
        waits: false,
        reply,
    });
    a.turn(1);
    assert!(a.j.engine().asked());
    a.driver.askers.clear();
    a.turn(2);
    assert!(!a.j.engine().asked());
}
