//! The thread's loop: build the agent, then take submissions, round, park
//! until the round's deadline or a wake. No panic drops the agent: its
//! permits stay held until `Host::discard` or the process exits.

use std::any::Any;
use std::mem::ManuallyDrop;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use super::{Agent, Factory, Health, Mono, Shared};

/// The thread's body. Every panic, even one outside the guarded steps,
/// ends in `Failed`; the thread then parks until `stop` before it exits.
pub(super) fn thread(shared: &Shared, factory: Factory, mono: &Mono) {
    let outcome = catch_unwind(AssertUnwindSafe(|| run(shared, factory, mono)));
    if let Err(panic) = outcome {
        failed(shared, panic, None);
    }
    let mut inner = shared.lock();
    inner.exited = true;
    drop(inner);
    shared.changed.notify_all();
}

fn run(shared: &Shared, factory: Factory, mono: &Mono) {
    // Never dropped by unwinding: only `end` drops it, once nothing is held.
    let mut agent = match catch_unwind(AssertUnwindSafe(factory)) {
        Ok(agent) => ManuallyDrop::new(agent),
        Err(panic) => return failed(shared, panic, None),
    };
    {
        let mut inner = shared.lock();
        inner.health = if inner.stop {
            Health::Draining
        } else {
            Health::Running
        };
    }
    loop {
        // Take before the round: a submission after this leaves the kick
        // set, so the park below returns at once (no lost wake).
        let (taken, stop) = {
            let mut inner = shared.lock();
            (inner.queue.take(), inner.stop)
        };
        let step = catch_unwind(AssertUnwindSafe(|| {
            for (root, worktree) in taken {
                agent.register(root, worktree);
            }
            agent.round()
        }));
        let round = match step {
            Ok(round) => round,
            // The agent stays undropped: claims owners still run keep their
            // permits.
            Err(panic) => return failed(shared, panic, Some(agent)),
        };
        let tracked = agent.tracked();
        let (counts, io, stats) = (agent.counts(), agent.io(), agent.stats());
        let timeout = (round.next).map(|next| Duration::from_millis(next.saturating_sub(mono())));
        let mut inner = shared.lock();
        let done = stop && tracked == 0 && inner.queue.is_empty();
        let s = &mut inner.snapshot;
        s.rounds += 1;
        s.last = Some(round);
        (s.counts, s.io, s.stats, s.tracked) = (counts, io, stats, tracked);
        if done {
            drop(inner);
            return end(shared, agent);
        }
        s.parks += 1;
        s.untimed += u64::from(timeout.is_none());
        drop(inner);
        agent.wait(timeout.unwrap_or(Duration::MAX));
    }
}

/// Nothing is held: drop the agent (its pools are empty) and end.
fn end(shared: &Shared, agent: ManuallyDrop<Agent>) {
    drop(ManuallyDrop::into_inner(agent));
    shared.lock().health = Health::Ended;
}

/// Records the first failure, drops what was queued, and parks without a
/// timer until `stop`. The panic payload is never dropped: its own drop
/// could panic again. The agent goes only on `discard`.
fn failed(shared: &Shared, panic: Box<dyn Any + Send>, agent: Option<ManuallyDrop<Agent>>) {
    let why = (panic.downcast_ref::<&str>().map(|s| s.to_string()))
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "the host agent panicked".into());
    std::mem::forget(panic);
    let mut inner = shared.lock();
    if !matches!(inner.health, Health::Failed(_)) {
        inner.health = Health::Failed(why);
    }
    let queued = inner.queue.take();
    drop(inner);
    drop(queued);
    let mut inner = shared.lock();
    while !inner.stop {
        inner = (shared.changed.wait(inner)).unwrap_or_else(|p| p.into_inner());
    }
    let discard = inner.discard;
    drop(inner);
    if let Some(agent) = agent.filter(|_| discard)
        && let Err(again) = catch_unwind(AssertUnwindSafe(|| {
            drop(ManuallyDrop::into_inner(agent));
        }))
    {
        std::mem::forget(again);
    }
}
