//! The agent's side. One `Exchange` per host-enabled `Capacity`. Every call
//! takes the pool mutex briefly and never does I/O: the agent polls, drops
//! the lock, does its file work, then replies.

use super::super::{Admission, State, host::Gate};
use super::{Answer, Limits, Notice, Prepared, Purpose, Reply, Root, Stage, Stats};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

/// The host agent's handle. Not cloneable: one agent per clone.
pub struct Exchange {
    state: Arc<Mutex<State>>,
    signal: Arc<Condvar>,
}

impl Exchange {
    pub(in crate::capacity) fn new(state: Arc<Mutex<State>>, signal: Arc<Condvar>) -> Self {
        Self { state, signal }
    }

    /// Everything the agent must act on, coalesced per root. `now` is the
    /// clone's monotonic origin, read after the agent's last I/O.
    pub fn poll(&mut self, now: u64) -> Vec<Notice> {
        let mut state = self.state.lock().unwrap();
        state.host_clock(now);
        let without: Vec<(u64, usize)> = (state.slots.keys())
            .map(|owner| (*owner, state.without_permits(*owner)))
            .collect();
        let Some(bridge) = state.bridge.as_mut() else {
            return Vec::new();
        };
        bridge.stats.polls += 1;
        bridge.dirty = false;
        bridge.lost = None;
        let mut out = Vec::new();
        for (owner, r) in &mut bridge.roots {
            let root = Root(*owner);
            let before = out.len();
            out.extend(
                r.withdrawn
                    .drain(..)
                    .map(|generation| Notice::Withdrawn { root, generation }),
            );
            out.extend(
                r.releases
                    .drain(..)
                    .map(|token| Notice::Release { root, token }),
            );
            for h in &mut r.holds {
                if h.stage != Stage::Staged && !h.claim_sent {
                    h.claim_sent = true;
                    let (generation, token) = (h.generation, h.token);
                    out.push(Notice::Claimed {
                        root,
                        generation,
                        token,
                    });
                }
                if h.grant < h.sent_grant {
                    h.sent_grant = h.grant;
                    let (token, workers) = (h.token, h.grant);
                    out.push(Notice::Shrink {
                        root,
                        token,
                        workers,
                    });
                }
            }
            for w in r.wanted.iter_mut().filter(|w| !w.sent) {
                w.sent = true;
                out.push(Notice::Demand {
                    root,
                    generation: w.generation,
                    purpose: Purpose::of(w.flight),
                    ask: w.ask,
                });
            }
            let tiers = without
                .iter()
                .find(|(o, _)| o == owner)
                .map_or(0, |(_, w)| *w);
            let workers = tiers.saturating_add(r.analysis);
            if !r.retired && workers != r.running_sent {
                r.running_sent = workers;
                out.push(Notice::Running { root, workers });
            }
            if !r.retired && r.quiet != r.quiet_sent {
                r.quiet_sent = r.quiet;
                out.push(Notice::Quiet {
                    root,
                    files: r.quiet,
                });
            }
            if r.retired && r.holds.is_empty() {
                out.push(Notice::Retired { root });
            }
            r.known |= out.len() > before;
        }
        bridge
            .roots
            .retain(|_, r| !r.retired || !r.holds.is_empty());
        out
    }

    /// The agent's look for `generation` holds `grant` permits under its
    /// `token`. `Stale` (gone, replaced, expired at `now`, retired, below the
    /// minimum or already answered): release the token now.
    pub fn staged(
        &mut self,
        now: u64,
        root: Root,
        generation: u64,
        token: u64,
        grant: usize,
    ) -> Reply {
        let mut state = self.state.lock().unwrap();
        state.host_clock(now);
        let Some(bridge) = state.bridge.as_mut() else {
            return Reply::Stale;
        };
        if !bridge.install(root.0, generation, token, grant) {
            return Reply::Stale;
        }
        tell(state, root, generation)
    }

    /// The agent's look for `generation` took nothing. `Stale`: the demand
    /// ended meanwhile; withdraw that generation in the driver.
    pub fn refused(&mut self, now: u64, root: Root, generation: u64, answer: Answer) -> Reply {
        let mut state = self.state.lock().unwrap();
        state.host_clock(now);
        let Some(bridge) = state.bridge.as_mut() else {
            return Reply::Stale;
        };
        let Some(r) = bridge.roots.get_mut(&root.0).filter(|r| !r.retired) else {
            return Reply::Stale;
        };
        let staged = r.holds.iter().any(|h| h.generation == generation);
        let Some(w) = r.wanted.iter_mut().find(|w| w.generation == generation) else {
            return Reply::Stale;
        };
        if staged {
            return Reply::Stale;
        }
        w.answer = Some(answer);
        if answer == Answer::Failed {
            r.failed = true;
            bridge.stats.failures += 1;
        }
        tell(state, root, generation)
    }

    /// What the last look of `root` read, for a wait's status, and why its
    /// pool cannot be used (`None`: it works). Call before the reply.
    pub fn report(&mut self, root: Root, gate: Option<Gate>, trouble: Option<String>) {
        let mut state = self.state.lock().unwrap();
        if let Some(r) = (state.bridge.as_mut()).and_then(|b| b.roots.get_mut(&root.0)) {
            r.gate = gate.or(r.gate);
            r.trouble = trouble.map(Into::into);
        }
    }

    /// The root's permanent widths. `false` for an unknown or retired root.
    pub fn limits(&mut self, root: Root, limits: Limits) -> bool {
        let mut state = self.state.lock().unwrap();
        let Some(r) = (state.bridge.as_mut())
            .and_then(|b| b.roots.get_mut(&root.0))
            .filter(|r| !r.retired)
        else {
            return false;
        };
        r.limits = Some(limits);
        // The agent registered this root: it hears `Retired` exactly once.
        r.known = true;
        true
    }

    /// Sleeps until there is work, a `Wake::kick`, or `timeout` passes;
    /// `Duration::MAX` sleeps with no timer. Returns whether there is work
    /// or a kick, and consumes the kick. A change between `poll` and this
    /// call is never missed: both flags are read under the lock that owners
    /// and submitters set them under, and `poll` leaves the kick set.
    pub fn wait(&mut self, timeout: Duration) -> bool {
        let state = self.state.lock().unwrap();
        let pending = |s: &mut State| s.bridge.as_ref().is_some_and(|b| b.work());
        let mut parked = false;
        let sleep = |s: &mut State| {
            let empty = !pending(s);
            if empty && std::mem::replace(&mut parked, true) {
                s.bridge.as_mut().unwrap().stats.empty_wakes += 1;
            }
            empty
        };
        let mut state = if timeout == Duration::MAX {
            self.signal.wait_while(state, sleep).unwrap()
        } else {
            let slept = self.signal.wait_timeout_while(state, timeout, sleep);
            slept.unwrap().0
        };
        let woke = pending(&mut state);
        if let Some(b) = state.bridge.as_mut() {
            b.kicked = false;
        }
        woke
    }

    /// A handle for whoever submits registrations to the agent's thread.
    pub fn wake(&self) -> Wake {
        Wake {
            state: self.state.clone(),
            signal: self.signal.clone(),
        }
    }

    /// The earliest clone-clock time a live demand lapses, so the agent can
    /// release its unclaimed stage or withdraw its refused wait without an
    /// owner call (expiry runs only when some call observes the clock).
    /// Renewals move it later and wake nobody. `None` without a demand.
    pub fn next_expiry(&self) -> Option<u64> {
        let state = self.state.lock().unwrap();
        (state.bridge.as_ref()?.roots.values())
            .flat_map(|r| r.wanted.iter().map(|w| w.expires))
            .min()
    }

    /// Roots, demands and tokens the bridge keeps now (a bound check).
    pub fn tracked(&self) -> usize {
        let state = self.state.lock().unwrap();
        state.bridge.as_ref().map_or(0, |b| {
            (b.roots.values())
                .map(|r| 1 + r.wanted.len() + r.holds.len() + r.releases.len() + r.withdrawn.len())
                .sum()
        })
    }

    pub fn stats(&self) -> Stats {
        let state = self.state.lock().unwrap();
        state
            .bridge
            .as_ref()
            .map_or_else(Stats::default, |b| b.stats)
    }
}

/// An answer is in place: let go of the lock, then wake who asked.
fn tell(state: MutexGuard<'_, State>, root: Root, generation: u64) -> Reply {
    let alarm = (state.bridge.as_ref()).and_then(|b| b.alarm(root.0, generation));
    drop(state);
    if let Some(alarm) = alarm {
        alarm();
    }
    Reply::Installed
}

/// The submitter's side of the agent's thread (032-389): states a root's
/// limits before the thread registers it, and wakes the thread. Memory
/// only, one brief lock per call.
#[derive(Clone)]
pub struct Wake {
    state: Arc<Mutex<State>>,
    signal: Arc<Condvar>,
}

impl Wake {
    /// Sets `admission`'s limits once, so its first planning turn sees
    /// them. The root stays unknown to the bridge: if it retires before
    /// the agent registers it, nothing is left. `Gone` for another pool's
    /// admission (serials alias across pools) or a retired root.
    pub fn prepare(&self, admission: &Admission, limits: Limits) -> Prepared {
        if !Arc::ptr_eq(&admission.pool.state, &self.state) {
            return Prepared::Gone;
        }
        let mut state = self.state.lock().unwrap();
        (state.bridge.as_mut()).map_or(Prepared::Gone, |b| b.prepare(admission.owner, limits))
    }

    /// Whether `root` is registered in this pool and not retired.
    pub fn live(&self, root: Root) -> bool {
        let state = self.state.lock().unwrap();
        state.bridge.as_ref().is_some_and(|b| b.live(root.0))
    }

    /// Wakes the agent's `wait`, now or at its next call.
    pub fn kick(&self) {
        let mut state = self.state.lock().unwrap();
        if let Some(b) = state.bridge.as_mut() {
            b.kick();
        }
        drop(state);
        self.signal.notify_all();
    }
}
