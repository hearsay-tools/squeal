//! Keeps the clone's pool thread alive (032-556). A thread that panics is
//! never a reason to stop the daemon: the same cause would stop the next
//! one too. The clone goes on inside its own limits, and a new thread
//! starts after a pause that doubles with each death.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use squeal_presence::host::HostEnv;
use squeal_scheduler::capacity::host::Config;
use squeal_scheduler::capacity::{Admission, Capacity, Exchange, Prepared, Root, Wake};

use super::super::Worktree;
use super::super::agent::limits_of;
use super::super::thread::{Health, Host, Submitted};
use super::platform::Source;
use super::{Runtime, State};

/// The longest pause is the first one doubled this often.
const DOUBLINGS: u32 = 5;
/// A thread that lived this many first pauses starts the count again.
const HEALTHY: u32 = 10;

/// Starts one agent thread on an exchange.
pub(super) type Start =
    Box<dyn Fn(Exchange, Arc<OnceLock<Source>>) -> std::io::Result<Host> + Send>;

pub(super) struct Keeper {
    start: Start,
    pause: Duration,
    /// `None` between a dead thread's end and the next start.
    pub host: Option<Host>,
    pub source: Arc<OnceLock<Source>>,
    wake: Wake,
    /// Every live worktree, for the next thread.
    roots: BTreeMap<Root, (HostEnv, Config)>,
    /// The last thread died and no other one started.
    dead: bool,
    /// Why.
    lost: String,
    deaths: u32,
    restarts: u64,
    started: Instant,
    due: Instant,
    pub stopped: bool,
}

impl Keeper {
    pub fn new(start: Start, pause: Duration, exchange: Exchange) -> std::io::Result<Self> {
        let source = Arc::new(OnceLock::new());
        let wake = exchange.wake();
        let host = Some(start(exchange, source.clone())?);
        let now = Instant::now();
        Ok(Self {
            start,
            pause,
            host,
            source,
            wake,
            roots: BTreeMap::new(),
            dead: false,
            lost: String::new(),
            deaths: 0,
            restarts: 0,
            started: now,
            due: now,
            stopped: false,
        })
    }

    /// Without a thread the worktree waits for the next one, and its limits
    /// are set at once: its own limits hold meanwhile.
    pub fn register(&mut self, admission: &Admission, worktree: Worktree) -> Submitted {
        if self.stopped {
            return Submitted::Closed;
        }
        let wake = &self.wake;
        self.roots.retain(|root, _| wake.live(*root));
        let kept = (worktree.env.clone(), worktree.config.clone());
        let queued = (self.host.as_ref()).map(|h| h.register(admission, worktree));
        let done = match queued {
            None | Some(Submitted::Closed) => {
                match self.wake.prepare(admission, limits_of(&kept.1)) {
                    Prepared::Fresh => Submitted::Queued,
                    Prepared::Duplicate | Prepared::Gone => Submitted::Dropped,
                }
            }
            Some(done) => done,
        };
        if done == Submitted::Queued {
            self.roots.insert(admission.root(), kept);
        }
        done
    }

    /// One look at the thread. A dead one's clone leaves the pool at once;
    /// its permits go when the tiers that hold them have ended.
    pub fn tend(&mut self, capacity: &Capacity, now: Instant) {
        if self.stopped {
            return;
        }
        if let Some(host) = &self.host {
            let Health::Failed(why) = host.health() else {
                return;
            };
            if !self.dead {
                self.died(capacity, why, now);
            }
            if capacity.host_held() {
                return;
            }
            drop(self.host.take_if(|h| h.discard()));
            return;
        }
        if now < self.due || capacity.host_held() {
            return;
        }
        let exchange = capacity.host_again();
        self.source = Arc::new(OnceLock::new());
        self.started = now;
        match (self.start)(exchange, self.source.clone()) {
            Ok(host) => {
                self.restarts += 1;
                self.dead = false;
                self.roots.retain(|root, _| self.wake.live(*root));
                for (root, (env, config)) in &self.roots {
                    host.again(*root, Runtime::worktree(env.clone(), config.clone()));
                }
                self.host = Some(host);
            }
            Err(e) => self.died(capacity, format!("cannot start a thread: {e}"), now),
        }
    }

    fn died(&mut self, capacity: &Capacity, why: String, now: Instant) {
        if now.duration_since(self.started) >= self.pause * HEALTHY {
            self.deaths = 0;
        }
        let pause = self.pause * 2_u32.pow(self.deaths.min(DOUBLINGS));
        self.deaths = self.deaths.saturating_add(1);
        self.due = now + pause;
        eprintln!("the thread of the shared test slots ended: {why}; next start in {pause:?}");
        capacity.host_lost(&why);
        (self.dead, self.lost) = (true, why);
    }

    pub fn state(&self) -> State {
        State {
            health: self.health(),
            restarts: self.restarts,
        }
    }

    pub fn health(&self) -> Health {
        let failed = || Health::Failed(self.lost.clone());
        self.host.as_ref().map_or_else(failed, Host::health)
    }
}
