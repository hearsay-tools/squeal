//! 032-361: remote work and local return under clone capacity, driven as
//! the daemon drives one owner (offer, finish, ack, interrupted), with the
//! fake SSH peer. Controls 1 to 6 of `research/beta-5-r6-routing.md`.
use super::*;
use squeal_scheduler::capacity::{Admission, Capacity, Usage};
use squeal_scheduler::{Allocation, FileId, Kind, Lane, RunId, Tier};

#[path = "capacity/pytest.rs"]
mod pytest;
#[path = "capacity/returns.rs"]
mod returns;
#[path = "capacity/slow_returns.rs"]
mod slow_returns;

struct Owner {
    pool: Capacity,
    seat: Admission,
    peer: Admission,
    /// One monotonic origin for every registration, as the daemon's pool.
    origin: std::time::Instant,
    now: u64,
    /// A loss under `not-run` is an engine problem by design.
    problems: bool,
    asked: Vec<Kind>,
    /// Usage while the last result was pending, before its exact ack.
    at_result: Option<Usage>,
}

impl Owner {
    fn new(limit: usize) -> Self {
        let pool = Capacity::new(limit.try_into().unwrap(), 2.try_into().unwrap());
        let seat = pool.register().unwrap();
        let peer = pool.register().unwrap();
        Self {
            pool,
            seat,
            peer,
            origin: std::time::Instant::now(),
            now: 0,
            problems: false,
            asked: vec![],
            at_result: None,
        }
    }
    /// Another registration's admitted local tier of `n` workers.
    fn hold(&mut self, n: usize) {
        let held = Tier {
            id: RunId(u64::MAX),
            lane: Lane(0),
            kind: Kind::Backlog,
            files: vec![FileId {
                project: 0,
                path: 0,
            }],
            allocation: Allocation::Local(n),
            started_at: 0,
            estimated_end: 0.0,
            deadline: None,
            pool: squeal_scheduler::PoolAsk::of(Kind::Backlog),
            many: false,
        };
        let mut turn = self.peer.turn(self.now);
        let grant = turn.offer(squeal_scheduler::Ask {
            lane: Lane(0),
            kind: Kind::Backlog,
            want: n,
            least: n,
            pool: squeal_scheduler::PoolAsk::of(Kind::Backlog),
        });
        assert_eq!(grant.unwrap().workers, n);
        turn.finish(Some(&held));
    }
    fn release(&mut self) {
        self.peer.turn(self.now).finish(None);
    }
    fn step(&mut self, e: &mut WorktreeEngine) -> Option<ResultBatch> {
        std::thread::sleep(Duration::from_millis(4));
        self.now = self.origin.elapsed().as_millis() as u64;
        let asked = &mut self.asked;
        let mut turn = self.seat.turn(self.now);
        let stepped = e.step_with(
            self.now,
            1000 + self.now as i64,
            |ask| {
                asked.push(ask.kind);
                turn.offer(ask)
            },
            |_| {},
        );
        turn.finish(e.active_tiers());
        stepped.unwrap();
        assert!(
            self.problems || e.control().problem.is_none(),
            "{:?}",
            e.status()
        );
        let (token, write) = e.pending()?;
        let batch = match write {
            Write::Results(b) => Some(b.clone()),
            _ => None,
        };
        if batch.is_some() {
            self.at_result = Some(self.pool.usage());
        }
        e.ack(token).unwrap();
        self.seat.turn(self.now).interrupted(e.active_tiers());
        batch
    }
    fn result(&mut self, e: &mut WorktreeEngine) -> ResultBatch {
        let mut batch = None;
        until(|| {
            batch = self.step(e);
            batch.is_some()
        });
        batch.unwrap()
    }
    fn usage(&self) -> Usage {
        self.pool.usage()
    }
}

fn usage(local: usize, unleased: usize) -> Usage {
    Usage {
        local,
        reserved: 0,
        unleased,
    }
}

fn calls(t: &Scratch) -> String {
    fs::read_to_string(t.0.join("calls")).unwrap_or_default()
}

fn ran_here(t: &Scratch) -> bool {
    t.0.join("local").exists()
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn control_1_remote_backlog_runs_while_local_is_saturated() {
    let t = Scratch::new("saturated");
    let mut o = Owner::new(1);
    o.hold(1);
    let mut e = with_capacity(&t, lane("box", "not-run"), single(), Some(&o.seat));
    e.wake_remote(true).unwrap();
    let b = o.result(&mut e);
    assert_eq!(b.files[0].remote.as_deref(), Some("box"), "{b:?}");
    assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
    assert!(o.asked.is_empty(), "a remote tier asks no local permit");
    assert!(!ran_here(&t));
    assert!(calls(&t).contains("admit background"), "{}", calls(&t));
    assert_eq!(o.usage(), usage(1, 0), "only the peer's slot");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn control_2_refused_remote_waits_there_and_cancels_with_nothing_here() {
    let t = Scratch::new("refusing");
    fs::write(t.0.join("wait-admission"), "").unwrap();
    let mut o = Owner::new(2);
    let mut e = with_capacity(&t, lane("box", "not-run"), single(), Some(&o.seat));
    e.wake_remote(true).unwrap();
    until(|| {
        assert!(o.step(&mut e).is_none());
        calls(&t).contains("waiting")
    });
    for _ in 0..10 {
        assert!(o.step(&mut e).is_none());
        assert_eq!(o.usage(), usage(0, 0), "waiting there costs nothing here");
    }
    e.cancel().unwrap();
    let b = o.result(&mut e);
    assert_eq!(b.end, End::Cancelled, "{b:?}");
    assert!(!ran_here(&t));
    assert!(!calls(&t).contains(" run "), "{}", calls(&t));
    assert_eq!(o.usage(), usage(0, 0));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn control_3_lost_under_local_waits_for_a_slot_then_runs_at_local_width() {
    let t = Scratch::new("lost-local");
    fs::write(t.0.join("local-peer"), "").unwrap();
    fs::write(t.0.join("lose-admit"), "").unwrap();
    let mut o = Owner::new(2);
    o.hold(2);
    let mut e = with_capacity(&t, lane("box", "local"), single(), Some(&o.seat));
    e.wake_remote(true).unwrap();
    let sent = o.result(&mut e);
    assert!(calls(&t).contains("admit background"), "{}", calls(&t));
    assert_eq!(sent.files[0].decision, Decision::Cancelled, "{sent:?}");
    assert!(sent.files[0].states.is_empty(), "queued again: {sent:?}");
    // It waits like any queued file: a second of steps runs nothing.
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(1) {
        assert!(o.step(&mut e).is_none());
        assert!(!calls(&t).contains(" run "), "{}", calls(&t));
        assert_eq!(o.usage(), usage(2, 0));
    }
    o.release();
    let b = o.result(&mut e);
    assert_eq!(b.files[0].remote, None, "{b:?}");
    assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
    assert!(ran_here(&t));
    assert!(o.asked.contains(&Kind::Backlog), "the planner asks for it");
    let paid = Some(usage(1, 0));
    assert_eq!(o.at_result, paid, "one file's local width, paid once");
    assert_eq!(o.usage(), usage(0, 0), "released by the exact ack");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn control_4_lost_under_not_run_never_runs_here() {
    let t = Scratch::new("lost-not-run");
    fs::write(t.0.join("local-peer"), "").unwrap();
    fs::write(t.0.join("lose-admit"), "").unwrap();
    let mut o = Owner::new(2);
    o.problems = true;
    let mut e = with_capacity(&t, lane("box", "not-run"), single(), Some(&o.seat));
    e.wake_remote(true).unwrap();
    until(|| {
        if let Some(b) = o.step(&mut e) {
            assert_ne!(b.files[0].decision, Decision::Accepted, "{b:?}");
            assert_eq!(b.files[0].remote, None, "{b:?}");
        }
        calls(&t).matches("admit ").count() == 2 && e.active_tier().is_none()
    });
    assert!(e.control().problem.unwrap().contains("not-run"));
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(1) {
        o.step(&mut e);
        assert!(!ran_here(&t), "not-run never falls back");
        assert_eq!(o.usage(), usage(0, 0));
    }
    assert_eq!(calls(&t).matches("admit ").count(), 2, "one reconnect");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn control_5_slow_and_group_runs_ask_the_remote_as_checkpoint_work() {
    for tier in ["slow", "group"] {
        let t = Scratch::new(tier);
        super::passes::project(&t, tier, false);
        let mut o = Owner::new(1);
        o.hold(1);
        let mut e = with_capacity(
            &t,
            lane("box", "not-run"),
            object! {"files"=>array!["a.test.mjs"]},
            Some(&o.seat),
        );
        e.wake_remote(true).unwrap();
        let b = o.result(&mut e);
        assert_eq!(b.files[0].remote.as_deref(), Some("box"), "{b:?}");
        let calls = calls(&t);
        assert!(calls.contains("admit checkpoint"), "{tier}: {calls}");
        assert!(!calls.contains("admit background"), "{tier}: {calls}");
        assert!(!o.asked.contains(&Kind::Slow), "D16: no local permit");
        assert_eq!(o.usage(), usage(1, 0));
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn control_6_an_edit_fallback_runs_while_a_peer_holds_every_slot() {
    let t = Scratch::new("edit-fallback");
    fs::write(t.0.join("local-peer"), "").unwrap();
    let mut o = Owner::new(2);
    let mut e = with_capacity(&t, lane("box", "local"), single(), Some(&o.seat));
    e.wake_remote(true).unwrap();
    let b = o.result(&mut e);
    assert_eq!(b.files[0].remote.as_deref(), Some("box"), "{b:?}");
    o.hold(2);
    fs::write(t.0.join("lose-admit"), "").unwrap();
    t.write(
        "a.test.mjs",
        "import test from 'node:test';test('works',()=>{})",
    );
    e.reconcile();
    let b = o.result(&mut e);
    assert!(calls(&t).contains("admit checkpoint"), "{}", calls(&t));
    assert_eq!(b.files[0].remote, None, "{b:?}");
    assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
    assert!(ran_here(&t), "no wait behind the peer's background slots");
    assert_eq!(o.at_result, Some(usage(2, 1)), "its unleased charge, once");
    assert_eq!(o.usage(), usage(2, 0));
    e.shutdown().unwrap();
}
