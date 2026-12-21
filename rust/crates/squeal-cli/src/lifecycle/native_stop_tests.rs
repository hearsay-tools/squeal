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
    pings: VecDeque<Pong>,
    stats: VecDeque<Value>,
    unregisters: VecDeque<Reply>,
    /// Every Unregister sent: (incarnation greeted, registration id).
    sent: Vec<(String, String)>,
    held: bool,
}

impl Script {
    fn new(stats: Vec<Value>) -> Self {
        Self {
            pings: VecDeque::from([ready(SERVER)]),
            stats: stats.into(),
            unregisters: VecDeque::new(),
            sent: vec![],
            held: true,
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
        stop_with(self, WT, false, Instant::now() + wait)
    }
}

impl RetireOps for Script {
    fn ping(&mut self, _: Instant) -> io::Result<Pong> {
        Ok(Self::next(&mut self.pings))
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
    fn held(&mut self) -> Result<bool> {
        Ok(self.held)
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

/// After our Unregister, a successor (starting, or active under another id)
/// is never unregistered. The existing post-Unregister wait still runs to
/// its deadline.
#[test]
fn after_unregister_a_successor_is_never_stopped() {
    for successor in [starting(), active(REG3)] {
        let mut clone = Script::new(vec![starting(), active(REG1), successor]);
        clone.unregisters.push_back(Ok(Ok(object! {})));
        let lingering = clone.stop(SHORT).unwrap().expect_err("not an answer");
        assert!(!lingering.starting);
        assert_eq!(clone.sent, sent(REG1));
    }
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

/// A new incarnation while we only watched a starting row: we never acted,
/// so its registration of this checkout is the target, unregistered on
/// the incarnation whose Stats named it.
#[test]
fn a_restart_while_only_watching_targets_the_new_owner() {
    let mut clone = Script::new(vec![
        starting(),
        inventory(SUCCESSOR, Some(row(WT, "active", Some(REG3)))),
        inventory(SUCCESSOR, None),
    ]);
    clone.pings = VecDeque::from([ready(SERVER), ready(SUCCESSOR)]);
    clone.unregisters.push_back(Ok(Ok(object! {})));
    assert!(matches!(clone.stop(WAIT).unwrap(), Ok(true)));
    assert_eq!(clone.sent, vec![(SUCCESSOR.into(), REG3.into())]);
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
