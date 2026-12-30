//! 032-369: `stop` against its own worktree's `starting` row, cut
//! deterministically. A scripted clone answers each ping and Stats in
//! order (the last answer repeats), so every interleaving of a stop with a
//! first registration or a startup intent is replayed exactly.
use super::*;
use squeal_json::object;
use std::{collections::VecDeque, time::Duration};

const SERVER: &str = "0123456789abcdef0123456789abcdef";
const SUCCESSOR: &str = "fedcba9876543210fedcba9876543210";
const WT: &str = "0123456789abcdef";
const OTHER: &str = "fedcba9876543210";
const REG1: &str = "11111111111111111111111111111111";
const REG2: &str = "22222222222222222222222222222222";
const REG3: &str = "33333333333333333333333333333333";

fn ready(incarnation: &str) -> Pong {
    Pong {
        version: "0.1.812".into(),
        clone_id: "0123456789abcdef".into(),
        incarnation: incarnation.into(),
        lifecycle: Lifecycle::Ready,
    }
}

fn row(worktree: &str, phase: &str, registration: Option<&str>) -> Value {
    object! {
        "worktree" => worktree,
        "phase" => phase,
        "registration" => registration.map_or(Value::Null, Value::from),
    }
}

fn inventory(incarnation: &str, target: Option<Value>) -> Value {
    with(incarnation, target.into_iter().collect())
}

/// A sibling `OTHER` is always active; `more` follows it.
fn with(incarnation: &str, more: Vec<Value>) -> Value {
    let mut roots = vec![row(OTHER, "active", Some(REG2))];
    roots.extend(more);
    object! { "server" => incarnation, "roots" => Value::Array(roots) }
}

fn starting() -> Value {
    inventory(SERVER, Some(row(WT, "starting", None)))
}
fn active(reg: &str) -> Value {
    inventory(SERVER, Some(row(WT, "active", Some(reg))))
}
fn retiring(reg: &str) -> Value {
    inventory(SERVER, Some(row(WT, "retiring", Some(reg))))
}
fn absent() -> Value {
    inventory(SERVER, None)
}

type Reply = io::Result<std::result::Result<Value, Refusal>>;

struct Script {
    /// `None`: no endpoint answers (absent), as a ping loss.
    pings: VecDeque<Option<Pong>>,
    stats: VecDeque<Value>,
    unregisters: VecDeque<Reply>,
    /// Every Unregister sent: (incarnation greeted, registration id).
    sent: Vec<(String, String)>,
    /// Whether the lifetime lock is still held, read on a ping loss.
    held: VecDeque<bool>,
}

impl Script {
    fn new(stats: Vec<Value>) -> Self {
        Self {
            pings: VecDeque::from([Some(ready(SERVER))]),
            stats: stats.into(),
            unregisters: VecDeque::new(),
            sent: vec![],
            held: VecDeque::from([true]),
        }
    }
    fn next<T: Clone>(q: &mut VecDeque<T>) -> T {
        if q.len() > 1 {
            q.pop_front().unwrap()
        } else {
            q.front().cloned().expect("script ran out")
        }
    }
    fn stop(&mut self, wait: Duration) -> Result<std::result::Result<bool, Lingering>> {
        stop_with(self, WT, false, Instant::now() + wait, None)
    }
}

impl RetireOps for Script {
    fn ping(&mut self, _: Instant) -> io::Result<Pong> {
        Self::next(&mut self.pings).ok_or_else(|| io::ErrorKind::NotFound.into())
    }
    fn stats(&mut self, _: &Pong, _: Instant) -> Reply {
        Ok(Ok(Self::next(&mut self.stats)))
    }
    fn unregister(&mut self, owner: &Pong, registration: String, _: Instant) -> Reply {
        self.sent.push((owner.incarnation.clone(), registration));
        self.unregisters.pop_front().expect("unexpected unregister")
    }
    fn shutdown(&mut self, _: &Pong, _: Instant) -> Reply {
        panic!("a worktree stop never shuts the clone down")
    }
    fn abandon(&mut self, _: &Pong, _: Instant) -> Reply {
        panic!("unexpected end of a start")
    }
    fn held(&mut self) -> Result<bool> {
        Ok(Self::next(&mut self.held))
    }
}

const WAIT: Duration = Duration::from_secs(5);
const SHORT: Duration = Duration::from_millis(300);

fn sent(reg: &str) -> Vec<(String, String)> {
    vec![(SERVER.into(), reg.into())]
}

/// The reported loss: the stop met its own `starting` row. It must wait,
/// then unregister exactly the registration that start produced, once.
#[test]
fn own_starting_then_active_unregisters_that_exact_id_once() {
    let mut clone = Script::new(vec![starting(), starting(), active(REG1), absent()]);
    clone.unregisters.push_back(Ok(Ok(object! {})));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, sent(REG1));
}

/// The start gave its reservation back (a stop or expiry under it): nothing
/// was running, nothing is asked to stop.
#[test]
fn own_starting_then_absent_stops_nothing() {
    let mut clone = Script::new(vec![starting(), absent()]);
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(false)));
    assert!(clone.sent.is_empty());
}

/// Starting is not Absent: a registration still starting at the deadline
/// is reported as lingering (an error from `stop`), never as "no daemon".
#[test]
fn own_starting_until_the_deadline_lingers_and_sends_nothing() {
    let mut clone = Script::new(vec![starting()]);
    let lingering = clone.stop(SHORT).unwrap().expect_err("not an answer");
    assert!(lingering.starting);
    assert!(clone.sent.is_empty());
}

/// A sibling's starting row is not the target, before or after it.
#[test]
fn a_sibling_starting_is_never_the_target() {
    let sibling = |target: Option<Value>| {
        let mut more: Vec<Value> = target.into_iter().collect();
        more.push(row("00000000000000ff", "starting", None));
        with(SERVER, more)
    };
    let mut clone = Script::new(vec![sibling(None)]);
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(false)));
    assert!(clone.sent.is_empty());

    let mut clone = Script::new(vec![sibling(Some(row(WT, "active", Some(REG1)))), absent()]);
    clone.unregisters.push_back(Ok(Ok(object! {})));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, sent(REG1));
}

/// The whole inventory is still validated while the target is starting.
#[test]
fn a_malformed_inventory_around_a_starting_target_fails_closed() {
    let own = || row(WT, "starting", None);
    let duplicate = with(SERVER, vec![own(), row(WT, "active", Some(REG1))]);
    let bad_sibling = with(
        SERVER,
        vec![own(), row("00000000000000ff", "active", Some(REG2))],
    );
    let registered_starting = inventory(SERVER, Some(row(WT, "starting", Some(REG1))));
    for bad in [duplicate, bad_sibling, registered_starting] {
        let mut clone = Script::new(vec![starting(), bad]);
        let err = clone.stop(WAIT).unwrap_err();
        assert!(err.to_string().contains("invalid data"), "{err}");
        assert!(clone.sent.is_empty());
    }
}

/// After Busy, a recheck that finds the target's own row starting again is
/// a successor. Never adopted, never reported absent, never resent.
#[test]
fn busy_then_a_successor_starting_fails_without_adoption() {
    let mut clone = Script::new(vec![active(REG1), starting(), active(REG3)]);
    clone.unregisters.push_back(Ok(Err(Refusal::Busy)));
    let err = clone.stop(WAIT).unwrap_err();
    assert!(err.to_string().contains("starting"), "{err}");
    assert_eq!(clone.sent, sent(REG1));

    let mut clone = Script::new(vec![starting(), active(REG1), starting()]);
    clone.unregisters.push_back(Ok(Err(Refusal::NotRegistered)));
    assert!(clone.stop(WAIT).is_err());
    assert_eq!(clone.sent, sent(REG1));
}

/// Busy, then the target retiring or gone: the existing outcomes.
#[test]
fn busy_then_retiring_or_absent_keep_their_outcomes() {
    let mut clone = Script::new(vec![starting(), active(REG1), retiring(REG1), absent()]);
    clone.unregisters.push_back(Ok(Err(Refusal::Busy)));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, sent(REG1));

    let mut clone = Script::new(vec![starting(), active(REG1), absent()]);
    clone.unregisters.push_back(Ok(Err(Refusal::Busy)));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(false)));
    assert_eq!(clone.sent, sent(REG1));
}

fn busy(times: usize) -> VecDeque<Reply> {
    (0..times).map(|_| Ok(Err(Refusal::Busy))).collect()
}

/// 032-604: a session's start holds the clone for as long as it writes. The
/// stop asks for the same registration again until the start is done.
#[test]
fn busy_under_a_session_start_is_asked_again() {
    let mut stats = vec![active(REG1); 7];
    stats.push(absent());
    let mut clone = Script::new(stats);
    clone.unregisters = busy(3);
    clone.unregisters.push_back(Ok(Ok(object! {})));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, vec![sent(REG1).remove(0); 4]);
}

/// The same daemon ends as a whole meanwhile, or another stop ended the
/// registration: it was there, and is stopped.
#[test]
fn busy_then_gone_is_stopped() {
    let mut clone = Script::new(vec![active(REG1)]);
    clone.pings = pings(vec![Some((SERVER, Lifecycle::Ready)), None]);
    clone.held = VecDeque::from([true, false]);
    clone.unregisters = busy(1);
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));

    let mut clone = Script::new(vec![active(REG1)]);
    clone.pings = pings(vec![
        Some((SERVER, Lifecycle::Ready)),
        Some((SERVER, Lifecycle::Ready)),
        None,
    ]);
    clone.held = VecDeque::from([false]);
    clone.unregisters = busy(1);
    clone.unregisters.push_back(Ok(Err(Refusal::Unavailable)));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));

    let mut clone = Script::new(vec![active(REG1), active(REG1), absent()]);
    clone.unregisters = busy(1);
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, sent(REG1));
}

/// Asked again, but never for a registration that came after it.
#[test]
fn busy_then_a_successor_is_never_stopped() {
    for later in [active(REG3), starting()] {
        for seen in [1, 2] {
            let mut stats = vec![active(REG1); seen];
            stats.push(later.clone());
            let mut clone = Script::new(stats);
            clone.unregisters = busy(1);
            let err = clone.stop(WAIT).unwrap_err();
            assert!(err.to_string().contains("new registration"), "{err}");
            assert_eq!(clone.sent, sent(REG1));
        }
    }
}

/// A start that never ends is an error at the deadline, not an endless wait.
#[test]
fn busy_until_the_deadline_lingers() {
    let mut clone = Script::new(vec![active(REG1)]);
    clone.unregisters = busy(1000);
    let lingering = clone.stop(SHORT).unwrap().expect_err("not an answer");
    assert!(!lingering.starting);
}

/// A new active id, like a new clone, ends the wait for the old one.
/// Neither a pending intent nor the original id is that proof.
#[test]
fn after_unregister_a_successor_is_never_stopped() {
    for unresolved in [starting(), active(REG1), pending(active(REG3))] {
        let mut clone = Script::new(vec![active(REG1), unresolved]);
        clone.unregisters.push_back(Ok(Ok(object! {})));
        assert!(clone.stop(SHORT).unwrap().is_err());
        assert_eq!(clone.sent, sent(REG1));
    }
    let mut clone = Script::new(vec![active(REG1), starting(), active(REG3)]);
    clone.unregisters.push_back(Ok(Ok(object! {})));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, sent(REG1));
}

/// The failed fence and an unknown outcome keep their meaning after a
/// starting row: an error, one Unregister, no resend.
#[test]
fn failed_cleanup_and_lost_replies_are_not_resent() {
    let mut clone = Script::new(vec![starting(), active(REG1)]);
    clone
        .unregisters
        .push_back(Ok(Ok(object! { "cleanupFailed" => true })));
    let err = clone.stop(WAIT).unwrap_err();
    assert!(err.to_string().contains("cleanup failed"), "{err}");
    assert_eq!(clone.sent, sent(REG1));

    let mut clone = Script::new(vec![starting(), active(REG1)]);
    clone
        .unregisters
        .push_back(Err(io::ErrorKind::ConnectionReset.into()));
    assert!(clone.stop(WAIT).is_err());
    assert_eq!(clone.sent, sent(REG1));
}

fn pings(pings: Vec<Option<(&str, Lifecycle)>>) -> VecDeque<Option<Pong>> {
    pings
        .into_iter()
        .map(|p| {
            p.map(|(incarnation, lifecycle)| Pong {
                lifecycle,
                ..ready(incarnation)
            })
        })
        .collect()
}

fn successor_active() -> Value {
    inventory(SUCCESSOR, Some(row(WT, "active", Some(REG3))))
}

/// Watching its own starting row or pending intent pins that clone. A new
/// clone before it resolves fails closed: no Unregister of the successor,
/// no "stopped", no "no daemon", so no mark is recorded either.
#[test]
fn a_new_clone_while_watching_fails_closed() {
    for watched in [starting(), pending(absent())] {
        let mut clone = Script::new(vec![watched, successor_active()]);
        clone.pings = pings(vec![
            Some((SERVER, Lifecycle::Ready)),
            Some((SUCCESSOR, Lifecycle::Ready)),
        ]);
        let err = clone.stop(WAIT).unwrap_err();
        assert!(err.to_string().contains("replaced"), "{err}");
        assert!(clone.sent.is_empty());
    }
}

/// The same through a transient ping loss (lock still held), and when the
/// pinned clone is simply gone (lock released): never a success or absent.
#[test]
fn a_ping_loss_while_watching_never_answers_absent() {
    let mut clone = Script::new(vec![starting(), successor_active()]);
    clone.pings = pings(vec![
        Some((SERVER, Lifecycle::Ready)),
        None,
        Some((SUCCESSOR, Lifecycle::Ready)),
    ]);
    let err = clone.stop(WAIT).unwrap_err();
    assert!(err.to_string().contains("replaced"), "{err}");
    assert!(clone.sent.is_empty());

    let mut clone = Script::new(vec![pending(absent())]);
    clone.pings = pings(vec![Some((SERVER, Lifecycle::Ready)), None]);
    clone.held = VecDeque::from([false]);
    let err = clone.stop(WAIT).unwrap_err();
    assert!(err.to_string().contains("exited"), "{err}");
    assert!(clone.sent.is_empty());
}

/// A transient loss, then the pinned clone again: it resolves there and the
/// stop acts on it as usual.
#[test]
fn the_pinned_clone_back_after_a_ping_loss_resolves_normally() {
    let mut clone = Script::new(vec![starting(), active(REG1), absent()]);
    clone.pings = pings(vec![
        Some((SERVER, Lifecycle::Ready)),
        None,
        Some((SERVER, Lifecycle::Ready)),
    ]);
    clone.unregisters.push_back(Ok(Ok(object! {})));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, sent(REG1));
}

/// Ordinary discovery is unchanged: with nothing watched yet, the clone
/// that answers is the owner, whichever incarnation it is.
#[test]
fn ordinary_discovery_still_targets_whichever_clone_answers() {
    let mut clone = Script::new(vec![successor_active(), inventory(SUCCESSOR, None)]);
    clone.pings = pings(vec![None, Some((SUCCESSOR, Lifecycle::Ready))]);
    clone.unregisters.push_back(Ok(Ok(object! {})));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, vec![(SUCCESSOR.into(), REG3.into())]);
}

/// After our Unregister the existing rule stands: a new clone ends the
/// stop as stopped, and its registration is never touched.
#[test]
fn after_unregister_a_new_clone_keeps_the_existing_answer() {
    let mut clone = Script::new(vec![starting(), active(REG1)]);
    clone.pings = pings(vec![
        Some((SERVER, Lifecycle::Ready)),
        Some((SERVER, Lifecycle::Ready)),
        Some((SUCCESSOR, Lifecycle::Ready)),
    ]);
    clone.unregisters.push_back(Ok(Ok(object! {})));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, sent(REG1));
}

/// The pinned clone itself shutting down retires everything on it, the
/// starting row included: the existing Stopping answer, no Unregister.
#[test]
fn the_pinned_clone_stopping_is_its_resolution() {
    let mut clone = Script::new(vec![starting()]);
    clone.pings = pings(vec![
        Some((SERVER, Lifecycle::Ready)),
        Some((SERVER, Lifecycle::Stopping)),
        None,
    ]);
    clone.held = VecDeque::from([false]);
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert!(clone.sent.is_empty());
}

fn pending(mut stats: Value) -> Value {
    if let Value::Object(o) = &mut stats {
        o.insert("intents", Value::Array(vec![Value::from(WT)]));
    }
    stats
}

/// A startup intent taken at Ready and not resolved (Stats `intents`) is
/// Starting even with no row (before its reservation, or while its History
/// drains) or beside a registration that won: the stop waits for it, then
/// acts on what is there. It never unregisters while the intent can still
/// start the root after it.
#[test]
fn a_pending_intent_is_waited_for_with_or_without_a_row() {
    let mut clone = Script::new(vec![
        pending(absent()),
        pending(starting()),
        active(REG1),
        absent(),
    ]);
    clone.unregisters.push_back(Ok(Ok(object! {})));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, sent(REG1));

    let mut clone = Script::new(vec![
        pending(active(REG1)),
        pending(active(REG1)),
        active(REG1),
        absent(),
    ]);
    clone.unregisters.push_back(Ok(Ok(object! {})));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, sent(REG1));

    // It resolved without starting: nothing to stop.
    let mut clone = Script::new(vec![pending(absent()), absent()]);
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(false)));
    assert!(clone.sent.is_empty());

    // Still pending at the deadline: an error from `stop`, never "no daemon".
    let mut clone = Script::new(vec![pending(absent())]);
    let lingering = clone.stop(SHORT).unwrap().expect_err("not an answer");
    assert!(lingering.starting);
    assert!(clone.sent.is_empty());
}

/// Malformed intent evidence fails closed, before any Unregister.
#[test]
fn malformed_intent_evidence_fails_closed() {
    let mut bad = active(REG1);
    if let Value::Object(o) = &mut bad {
        o.insert(
            "intents",
            Value::Array(vec![Value::from(WT), Value::from(WT)]),
        );
    }
    let mut clone = Script::new(vec![bad]);
    let err = clone.stop(WAIT).unwrap_err();
    assert!(err.to_string().contains("invalid data"), "{err}");
    assert!(clone.sent.is_empty());
}
