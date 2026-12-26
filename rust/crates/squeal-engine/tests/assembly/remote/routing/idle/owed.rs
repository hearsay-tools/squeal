//! 032-752: a connection that is still owed keeps no machine awake, and
//! wakes it three times for one request.
use super::{
    boot::{configured, edit, ran_once},
    *,
};

const MINUTE: i64 = 60_000;

struct Owed {
    t: Scratch,
    clock: Arc<AtomicI64>,
    e: WorktreeEngine,
    now: u64,
}
impl Owed {
    /// Asleep, with the idle limit at one minute and one edit to run.
    fn new(runners: &str, gate: &str) -> Self {
        let t = Scratch::new("owed");
        configured(&t, runners);
        let mut o = Self::start(t);
        until(|| {
            assert!(pump(&mut o.e, 0).is_none());
            o.e.control().ready
        });
        o.sleeps(MINUTE);
        o.gate(gate, true);
        edit(&o.t, runners, 2);
        o.e.reconcile();
        o.wakes();
        o
    }
    fn start(t: Scratch) -> Self {
        let clock = Arc::new(AtomicI64::new(0));
        let mut reg = t.reg();
        reg.call_timeout = Duration::from_secs(2);
        let peer = object! {"files"=>array!["a.test.mjs","test_sample.py"],"mixedPython"=>true};
        let e = pooled(&t, clock.clone(), peer, reg, |pool| {
            pool.insert("idleSleepMinutes", 1);
        });
        let now = 0;
        Self { t, clock, e, now }
    }
    fn gate(&self, name: &str, shut: bool) {
        let path = self.t.0.join(name);
        if shut {
            fs::write(path, "").unwrap();
        } else {
            fs::remove_file(path).unwrap();
        }
    }
    fn slept(&self) -> usize {
        operations(&self.t).matches("sleep").count()
    }
    /// A lane that connects again calls the hook of an awake machine too.
    fn woken(&self) -> usize {
        operations(&self.t).matches("sleep\nwake").count()
    }
    fn tries(&self) -> usize {
        let log = fs::read_to_string(self.t.0.join("ssh-tries"));
        log.unwrap_or_default().lines().count()
    }
    /// The engine goes on by itself until this holds.
    fn drive(&mut self, what: impl Fn(&mut Self) -> bool) {
        until_in(20, || {
            self.now += 500;
            assert!(pump(&mut self.e, self.now).is_none());
            what(self)
        });
    }
    fn failed_again(&mut self) {
        let failures = self.e.listing_failures();
        self.drive(|o| o.e.listing_failures() > failures);
    }
    /// The machine wakes now, and the connection fails.
    fn wakes(&mut self) {
        let (wakes, tries) = (self.woken(), self.tries());
        let before = self.e.listing_failures();
        self.drive(|o| o.woken() > wakes && o.tries() > tries && o.e.listing_failures() > before);
        assert_eq!(self.woken(), wakes + 1);
    }
    /// No scan is open.
    fn settled(&mut self) {
        until(|| {
            assert!(pump(&mut self.e, self.now).is_none());
            self.e.step(self.now, 1000 + self.now as i64).unwrap() > self.now + 10
        });
    }
    /// Asleep after exactly this much more time.
    fn sleeps(&mut self, after: i64) {
        self.settled();
        let sleeps = self.slept();
        self.clock.fetch_add(after - 1, SeqCst);
        self.looks_at_the_clock();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(self.slept(), sleeps);
        self.clock.fetch_add(1, SeqCst);
        until_in(4, || {
            self.looks_at_the_clock();
            self.slept() == sleeps + 1
        });
    }
    /// The machine's owner waits in real time. The end of a permit wakes it.
    fn looks_at_the_clock(&self) {
        drop(self.e.remote().unwrap().listing_retry());
    }
    /// A try during the idle time does not extend it.
    fn tries_then_sleeps(&mut self) {
        self.clock.fetch_add(MINUTE / 2, SeqCst);
        let tries = self.tries();
        self.drive(|o| o.tries() > tries);
        self.failed_again();
        self.sleeps(MINUTE / 2);
    }
    /// From the first wake of a request to the sleep after its last one.
    fn three_wakes(&mut self) {
        let wakes = self.woken();
        self.tries_then_sleeps();
        for pause in [MINUTE / 2, MINUTE] {
            self.clock.fetch_add(pause - 1, SeqCst);
            self.asleep_for_a_while();
            self.clock.fetch_add(1, SeqCst);
            self.wakes();
            self.sleeps(MINUTE);
        }
        assert_eq!(self.woken(), wakes + 2);
        for _ in 0..3 {
            self.clock.fetch_add(30 * MINUTE, SeqCst);
            self.asleep_for_a_while();
        }
    }
    fn asleep_for_a_while(&mut self) {
        let before = operations(&self.t);
        for _ in 0..40 {
            self.now += 1_000;
            self.settled();
        }
        assert_eq!(operations(&self.t), before);
    }
    fn ends(self) {
        self.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_machine_that_never_lets_ssh_in_wakes_three_times_for_one_request() {
    for runners in ["node", "pytest", "both"] {
        let mut o = Owed::new(runners, "no-ssh");
        o.three_wakes();
        let problem = o.e.control().problem.unwrap();
        assert!(problem.contains("Connection refused"), "{problem}");
        // The next request starts the count and the pauses anew.
        edit(&o.t, runners, 3);
        o.e.reconcile();
        o.wakes();
        o.three_wakes();
        // ssh is back, and nobody asks.
        o.gate("no-ssh", false);
        o.asleep_for_a_while();
        assert_eq!(o.woken(), 6);
        o.e.retry_failed();
        ran_once(&mut o.e, o.now);
        assert_eq!(o.woken(), 7);
        o.ends();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_machine_that_lets_ssh_in_has_answered() {
    for gate in ["no-node", "no-runner"] {
        for runners in ["node", "pytest", "both"] {
            let mut o = Owed::new(runners, gate);
            assert!(!o.e.remote().unwrap().wake_failed());
            o.tries_then_sleeps();
            o.clock.fetch_add(30 * MINUTE, SeqCst);
            o.asleep_for_a_while();
            o.gate(gate, false);
            o.asleep_for_a_while();
            assert_eq!(o.woken(), 1, "{gate} {runners}");
            o.e.retry_failed();
            ran_once(&mut o.e, o.now);
            assert_eq!(o.woken(), 2);
            o.ends();
        }
    }
}

/// Two saves during a retry on an awake machine.
fn saves(repaired: bool) {
    let mut o = Owed::new("node", "no-ssh");
    o.clock.fetch_add(MINUTE / 2, SeqCst);
    o.gate("hold-ssh", true);
    let tries = o.tries();
    o.drive(|o| o.tries() > tries);
    for n in [3, 4] {
        edit(&o.t, "node", n);
        o.e.reconcile();
        assert!(pump(&mut o.e, o.now).is_none());
    }
    o.gate("hold-ssh", false);
    o.failed_again();
    if repaired {
        o.gate("no-ssh", false);
        o.clock.fetch_add(MINUTE / 2, SeqCst);
        o.now += 60_000;
        ran_once(&mut o.e, o.now);
        assert_eq!(o.woken(), 1);
    } else {
        // They were a request, so the idle time and the count start there.
        o.sleeps(MINUTE);
        for pause in [MINUTE / 2, MINUTE / 2, MINUTE] {
            o.clock.fetch_add(pause, SeqCst);
            o.wakes();
            o.sleeps(MINUTE);
        }
        o.clock.fetch_add(30 * MINUTE, SeqCst);
        o.asleep_for_a_while();
        assert_eq!(o.woken(), 4);
    }
    o.ends();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn two_saves_during_a_retry_run_once() {
    saves(true);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn two_saves_during_a_retry_are_one_new_request() {
    saves(false);
}

#[derive(Clone, Copy, PartialEq)]
enum When {
    Before,
    After,
    Never,
}

/// The hook of the third wake fails. A request comes just before or after.
fn third(when: When) {
    let mut o = Owed::new("node", "no-ssh");
    o.sleeps(MINUTE);
    o.clock.fetch_add(MINUTE / 2, SeqCst);
    o.wakes();
    o.sleeps(MINUTE);
    o.gate("hold-wake", true);
    o.clock.fetch_add(MINUTE, SeqCst);
    o.drive(|o| o.woken() == 3);
    o.gate("no-ssh", false);
    let request = |o: &mut Owed| {
        edit(&o.t, "node", 3);
        o.e.reconcile();
    };
    if when == When::Before {
        request(&mut o);
        assert!(pump(&mut o.e, o.now).is_none());
    }
    o.gate("hold-wake", false);
    if when != When::Before {
        o.failed_again();
    }
    if when == When::After {
        request(&mut o);
    }
    // The machine's own limit for early tries, or the pause after three.
    let pause = if when == When::Never {
        2 * MINUTE
    } else {
        5_000
    };
    o.clock.fetch_add(pause, SeqCst);
    o.now += 60_000;
    ran_once(&mut o.e, o.now);
    assert!(operations(&o.t).ends_with("sleep\nwake\nwake\n"));
    o.ends();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_request_when_the_third_wake_fails_wakes_again() {
    third(When::Before);
    third(When::After);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_hook_that_fails_does_not_use_up_the_third_wake() {
    third(When::Never);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_request_during_a_wake_starts_the_count_after_it() {
    let t = Scratch::new("owed-during");
    configured(&t, "node");
    let mut o = Owed::start(t);
    until(|| {
        assert!(pump(&mut o.e, 0).is_none());
        o.e.control().ready
    });
    o.sleeps(MINUTE);
    o.gate("no-ssh", true);
    o.gate("slow-wake", true);
    edit(&o.t, "node", 2);
    o.e.reconcile();
    o.drive(|o| o.woken() == 1);
    edit(&o.t, "node", 3);
    o.e.reconcile();
    assert!(pump(&mut o.e, o.now).is_none());
    o.gate("slow-wake", false);
    o.drive(|o| o.tries() > 0 && o.e.listing_failures() > 0);
    o.sleeps(MINUTE);
    for pause in [MINUTE / 2, MINUTE / 2, MINUTE] {
        o.clock.fetch_add(pause, SeqCst);
        o.wakes();
        o.sleeps(MINUTE);
    }
    o.clock.fetch_add(30 * MINUTE, SeqCst);
    o.asleep_for_a_while();
    assert_eq!(o.woken(), 4);
    o.ends();
}

/// A command wakes the machine after the last wake for an edit.
fn command(alive: bool) {
    let mut o = Owed::new("node", "no-ssh");
    o.three_wakes();
    if alive {
        o.gate("no-ssh", false);
    }
    o.e.remote().unwrap().exec_begin("token").unwrap();
    o.e.remote().unwrap().exec_end("token");
    if alive {
        o.now += 60_000;
        ran_once(&mut o.e, o.now);
        assert_eq!(o.woken(), 4);
    } else {
        until(|| o.woken() == 4);
        o.three_wakes();
        assert_eq!(o.woken(), 6);
    }
    o.ends();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_command_after_the_last_wake_serves_the_edit() {
    command(true);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_command_after_the_last_wake_starts_the_count_anew() {
    command(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_missing_part_wakes_three_times_beside_its_sibling() {
    let t = Scratch::new("owed-gap");
    configured(&t, "both");
    fs::write(t.0.join("fail-py-list"), "").unwrap();
    let mut o = Owed::start(t);
    until(|| {
        assert!(pump(&mut o.e, 0).is_none());
        o.e.control().ready && !o.e.failed_runners().is_empty()
    });
    o.sleeps(MINUTE);
    o.gate("fail-py-list", false);
    o.gate("no-ssh", true);
    o.e.retry_failed();
    for pause in [0, MINUTE / 2, MINUTE] {
        o.clock.fetch_add(pause, SeqCst);
        let (wakes, tries) = (o.woken(), o.tries());
        o.drive(|o| o.woken() > wakes && o.tries() > tries);
        o.settled();
        // Its own retry in the idle time.
        o.clock.fetch_add(MINUTE / 2, SeqCst);
        let tries = o.tries();
        o.drive(|o| o.tries() > tries);
        o.sleeps(MINUTE / 2);
        assert!(o.e.control().ready);
    }
    o.clock.fetch_add(30 * MINUTE, SeqCst);
    o.asleep_for_a_while();
    assert_eq!(o.woken(), 3);
    o.gate("no-ssh", false);
    o.e.retry_failed();
    o.now += 60_000;
    until(|| {
        assert!(pump(&mut o.e, o.now).is_none());
        o.e.control().ready && o.e.failed_runners().is_empty()
    });
    assert_eq!(o.woken(), 4);
    o.ends();
}

/// Asleep, and the wake hook fails for one edit.
fn hook_fails(runners: &str) -> Owed {
    let t = Scratch::new("owed-hook");
    configured(&t, runners);
    let mut o = Owed::start(t);
    until(|| {
        assert!(pump(&mut o.e, 0).is_none());
        o.e.control().ready
    });
    o.sleeps(MINUTE);
    o.gate("fail-wake", true);
    edit(&o.t, runners, 2);
    o.e.reconcile();
    o.failed_again();
    o
}

/// The hook works again after this many tries. Each runner calls it once a try.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_runs_however_often_the_hook_failed() {
    let pauses = [30_000, 60_000, 120_000, 300_000, 600_000, 600_000];
    for (runners, calls) in [("node", 1), ("pytest", 1), ("both", 2)] {
        for tries in [3, 6] {
            let mut o = hook_fails(runners);
            for (i, pause) in pauses[..tries].iter().enumerate() {
                let hooks = "wake\n".repeat((i + 1) * calls);
                assert_eq!(operations(&o.t), format!("acquire\nsleep\n{hooks}"));
                o.clock.fetch_add(pause - 1, SeqCst);
                o.asleep_for_a_while();
                if i + 1 == tries {
                    o.gate("fail-wake", false);
                }
                o.clock.fetch_add(1, SeqCst);
                if i + 1 < tries {
                    o.failed_again();
                }
            }
            o.now += 60_000;
            ran_once(&mut o.e, o.now);
            assert_eq!(o.woken(), 1);
            o.ends();
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_hook_that_failed_leaves_all_three_wakes() {
    for runners in ["node", "both"] {
        let mut o = hook_fails(runners);
        o.clock.fetch_add(MINUTE / 2, SeqCst);
        o.failed_again();
        o.gate("fail-wake", false);
        o.gate("no-ssh", true);
        o.clock.fetch_add(MINUTE, SeqCst);
        let tries = o.tries();
        o.drive(|o| o.tries() > tries);
        o.settled();
        o.sleeps(MINUTE);
        // The pauses go on where the failed hooks left them.
        for pause in [2 * MINUTE, 5 * MINUTE] {
            o.clock.fetch_add(pause - 1, SeqCst);
            o.asleep_for_a_while();
            o.clock.fetch_add(1, SeqCst);
            o.wakes();
            o.sleeps(MINUTE);
        }
        o.clock.fetch_add(30 * MINUTE, SeqCst);
        o.asleep_for_a_while();
        assert_eq!(o.slept(), 4, "{runners}");
        o.ends();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_wait_after_the_last_wake_serves_the_edit() {
    let mut o = Owed::new("node", "no-ssh");
    o.three_wakes();
    o.gate("no-ssh", false);
    o.e.wake_remote(true).unwrap();
    o.now += 60_000;
    ran_once(&mut o.e, o.now);
    assert_eq!(o.woken(), 4);
    o.ends();
}
