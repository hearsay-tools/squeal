//! The private Fast worker alone runs on event time. The entry and dispatch
//! deadlines still use real instants. No gate is installed on Slow's thread.
use std::{
    cell::Cell,
    sync::mpsc::{Receiver, Sender},
    time::Instant,
};

pub(crate) struct Gate {
    pub(crate) paused: Sender<(u32, Instant)>,
    pub(crate) resume: Receiver<u64>,
}

thread_local! {
    pub(crate) static ELAPSED: Cell<Option<u64>> = const { Cell::new(None) };
    pub(crate) static GATE: Cell<Option<Gate>> = const { Cell::new(None) };
}

pub(super) fn delay(ms: u32, by: Instant) {
    if let Some(elapsed) = ELAPSED.get() {
        let remaining = by.saturating_duration_since(Instant::now());
        let gate = GATE.take().unwrap_or_else(|| {
            panic!("unexpected Delay({ms}) at +{elapsed}ms, {remaining:?} remaining")
        });
        gate.paused.send((ms, by)).unwrap();
        let next = gate.resume.recv_timeout(remaining).unwrap_or_else(|e| {
            panic!("Delay({ms}) at +{elapsed}ms, {remaining:?} to resume: {e}")
        });
        ELAPSED.set(Some(next));
    }
}
