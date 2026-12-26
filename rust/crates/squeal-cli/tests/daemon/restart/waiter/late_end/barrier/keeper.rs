//! 032-510, review r2: activity after a late end only silences the waiter
//! that holds the lock. The next Stop's waiter loses to it and leaves, so it
//! must still be there for the next failure.
use super::*;

impl Idle {
    /// This Stop is recorded in time. Its waiter finds the lock taken.
    fn stops_again(&self) {
        let before = turn(&self.repo, &self.key).0;
        end_turn(&self.repo);
        let (now, state) = turn(&self.repo, &self.key);
        assert!(now == before && state.idle.is_some());
        quiet(finish(&mut Waiter::start(&self.repo, "Stop", LONG)));
    }

    fn holds(&mut self) {
        assert!(alive(&mut self.waiter), "the only waiter left");
        assert_eq!(self.lock(), State::Held);
    }
}

#[test]
fn a_silenced_waiter_keeps_its_place_for_the_next_stop() {
    let mut s = open();
    s.ends_late();
    let frozen = Frozen::new(&s.repo);
    lost_tool(&s);
    drop(frozen);
    thread::sleep(LATE);
    s.holds();
    s.stops_again();
    s.holds();
    s.wakes();
}

/// The refusal reaches the daemon only after the next Stop's waiter left.
#[test]
fn a_waiter_that_refused_a_wake_waits_again() {
    let mut s = open();
    s.ends_late();
    let barrier = Barrier::new(&s.layout, At::Refusal);
    s.gate = None;
    barrier.reached();
    tool(&s.repo);
    barrier.go();
    barrier.reached();
    s.stops_again();
    barrier.go();
    s.wakes();
}

/// 032-510, beta.20: a refusal whose reply hangs must not hold the lock for the
/// second that the next turn's waiter has. A second test runs after the first.
#[test]
fn a_waiter_whose_refusal_gets_no_reply_hands_over_to_the_next_turn() {
    let (repo, layout, key) = session();
    let (listener, gate, _) = gated(&repo, &key);
    let file = |name| repo.root.join(name);
    fs::copy(file("x.test.mjs"), file("y.test.mjs")).unwrap();
    let waiter = Waiter::parked_for(&repo, "Stop", LONG);
    let gate = Some(gate);
    let mut s = Idle {
        repo,
        layout,
        key,
        listener,
        gate,
        waiter,
    };
    s.ends_late();
    let barrier = Barrier::new(&s.layout, At::RefusalReply);
    s.gate = None;
    barrier.reached();
    tool(&s.repo);
    barrier.go();
    barrier.reached();
    let before = turn(&s.repo, &s.key).0.turn;
    assert!(text(&batch(&s.repo)).contains(NEWS));
    assert_eq!(turn(&s.repo, &s.key).0.turn, before + 1);
    end_turn(&s.repo);
    assert!(s.ended());
    let next = Waiter::parked_for(&s.repo, "Stop", LONG);
    quiet(finish(&mut s.waiter));
    barrier.go();
    s.waiter = next;
    // The second look at the first test (032-904) comes at the same moment, in
    // either order. Only the second test's failure is news.
    let mut gates = vec![];
    until("the second test and the second look", &s.repo, || {
        gates.extend(s.listener.accept().ok());
        gates.len() == 2
    });
    drop(gates);
    s.wakes();
}

/// Silenced on its first look, in a turn whose late end was refused before.
/// Its own recorder still sleeps, which must not hold up its place either.
#[test]
fn a_waiter_silenced_at_its_start_keeps_its_place() {
    let (repo, layout, key) = session();
    let (listener, gate, _) = gated(&repo, &key);
    let now = turn(&repo, &key).0;
    waiter_lock::stopped_late(&layout, &key, waiter_lock::now_ms(), now.turn).unwrap();
    let go = repo.runtime.join("go");
    let waiter = slow_waiter(&repo, &go);
    let gate = Some(gate);
    let mut s = Idle {
        repo,
        layout,
        key,
        listener,
        gate,
        waiter,
    };
    tool(&s.repo);
    fs::write(go, "").unwrap();
    until("the lock", &s.repo, || {
        waiter_lock::state(&s.layout, &s.key).unwrap() == State::Held
    });
    // Past its first look, well inside its recorder's 2.25 s.
    thread::sleep(Duration::from_millis(200));
    s.stops_again();
    s.wakes();
}

/// It leaves for good, as the turn moved on before its first admission. Its
/// recorder still sleeps, and the next Stop's waiter has only a second.
#[test]
fn a_waiter_that_leaves_does_not_hold_the_lock_for_its_recorder() {
    let (repo, layout, key) = session();
    let (_listener, gate, _) = gated(&repo, &key);
    let held = || waiter_lock::state(&layout, &key).unwrap() == State::Held;
    let frozen = Frozen::new(&repo);
    let mut old = Waiter::start(&repo, "Stop", LONG);
    until("the lock", &repo, held);
    old.pause(&repo);
    drop(frozen);
    claude(&repo, "user-prompt-submit", "UserPromptSubmit", object! {});
    end_turn(&repo);
    let mut next = Waiter::parked_for(&repo, "Stop", LONG);
    old.signal("-CONT");
    quiet(finish(&mut old));
    drop(gate);
    woke(finish(&mut next));
}
