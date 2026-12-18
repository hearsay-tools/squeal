//! One registered Fast event, advanced by the test rather than by host scheduling.
//! Keep real I/O bounded: place the end of the virtual 2 s window at the fixture's
//! original deadline. A resumed call never gets a fresh event budget.
use super::{end, hooks};
use std::{
    cell::Cell,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
struct Time {
    wall: i64,
    instant: Instant,
}

#[derive(Default, Debug, PartialEq)]
struct Trace {
    remaining: Option<Duration>,
    active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::service) enum GitGate {
    Entry,
    Reentry,
}

struct Gate {
    at: GitGate,
    ready: mpsc::Sender<()>,
    resume: mpsc::Receiver<()>,
}

thread_local! {
    static PEER_FAST_CLOCK: Cell<Option<Time>> = const { Cell::new(None) };
    static TRACE: Cell<Trace> = Cell::default();
    static GIT: Cell<Option<Gate>> = const { Cell::new(None) };
}

pub(in crate::service) struct EventClock;

impl EventClock {
    pub(in crate::service) fn start() -> Self {
        let time = Time {
            wall: hooks::now().unwrap(),
            instant: end() - Duration::from_secs(2),
        };
        assert!(PEER_FAST_CLOCK.replace(Some(time)).is_none());
        Self
    }

    pub(in crate::service) fn advance(&self, ms: u32) {
        let mut time = PEER_FAST_CLOCK.get().unwrap();
        time.wall += i64::from(ms);
        time.instant += Duration::from_millis(ms.into());
        PEER_FAST_CLOCK.set(Some(time));
    }

    #[track_caller]
    pub(in crate::service) fn check(&self, remaining_ms: Option<u64>, active: bool) {
        assert_eq!(
            TRACE.take(),
            Trace {
                remaining: remaining_ms.map(Duration::from_millis),
                active
            }
        );
    }

    pub(in crate::service) fn gate_git(
        &self,
        at: GitGate,
        ready: mpsc::Sender<()>,
        resume: mpsc::Receiver<()>,
    ) {
        GIT.set(Some(Gate { at, ready, resume }));
    }
}

impl Drop for EventClock {
    fn drop(&mut self) {
        PEER_FAST_CLOCK.take();
        TRACE.take();
        GIT.take();
    }
}

pub(in crate::service) fn wall() -> Option<i64> {
    PEER_FAST_CLOCK.get().map(|t| t.wall)
}

pub(in crate::service) fn instant() -> Option<Instant> {
    PEER_FAST_CLOCK.get().map(|t| t.instant)
}

// Only translate a live budget. A Prepare with no time left must still
// fail registry::check, which compares the deadline to the real I/O clock.
pub(in crate::service) fn deadline(anchor: Instant, by: Instant, end: Instant) -> Instant {
    match instant() {
        Some(at) if by > anchor => end.min(at + (by - anchor)),
        _ => by,
    }
}

// Observe the actual matching slot, before an expired ID becomes Conflict.
pub(in crate::service) fn lookup(expiry: Instant, real: Instant) -> Instant {
    let Some(at) = instant() else { return real };
    let mut trace = TRACE.take();
    trace.remaining = Some(expiry.saturating_duration_since(at));
    TRACE.set(trace);
    at
}

pub(in crate::service) fn active_engine() {
    if instant().is_some() {
        let mut trace = TRACE.take();
        trace.active = true;
        TRACE.set(trace);
    }
}

fn pause(at: GitGate) {
    let Some(gate) = GIT.take() else { return };
    if gate.at != at {
        GIT.set(Some(gate));
        return;
    }
    gate.ready.send(()).unwrap();
    gate.resume
        .recv_timeout(Duration::from_secs(8))
        .unwrap_or_else(|e| panic!("Fast Git {at:?} not released: {e}"));
}

pub(in crate::service) fn before_git() {
    pause(GitGate::Entry);
}

pub(in crate::service) fn after_git() {
    pause(GitGate::Reentry);
}
