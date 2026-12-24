//! A clone with its host agent on its own thread: the clock, a gate the
//! factory waits on, and a hook that runs inside the driver's I/O.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use squeal_daemon::host_pool::HostPools;
use squeal_daemon::host_pool::agent::Agent;
use squeal_daemon::host_pool::thread::{Factory, Health, Host, Snapshot, Submitted};
use squeal_scheduler::capacity::host::Config;
use squeal_scheduler::capacity::{Admission, Capacity, Exchange};

use crate::common::{self, Clock, Runtime};

/// How far ahead of the clone clock an offer is made (ms) that must outlast a
/// busy machine's rounds: a round there can need more than its 250 ms.
pub const AHEAD: u64 = 2_000;

/// The clone clock: real elapsed ms from 1 000.
#[derive(Clone)]
pub struct Mono(Instant);

impl Mono {
    pub fn new() -> Self {
        Self(Instant::now())
    }
    pub fn now(&self) -> u64 {
        1_000 + self.0.elapsed().as_millis() as u64
    }
}

/// A door that stays shut until opened.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    pub fn open(&self) {
        *self.0.0.lock().unwrap() = true;
        self.0.1.notify_all();
    }
    pub fn pass(&self) {
        let open = self.0.0.lock().unwrap();
        drop(self.0.1.wait_while(open, |o| !*o).unwrap());
    }
}

type Armed = Box<dyn FnOnce() + Send>;
type Wall = Box<dyn Fn() -> i64 + Send>;
type Ticks = Box<dyn Fn() -> u64 + Send>;

/// Runs once inside the driver's next wall-clock read (a look, a
/// registration, a refresh): a panic or a stall in the middle of I/O.
#[derive(Clone, Default)]
pub struct InIo(Arc<Mutex<Option<Armed>>>);

impl InIo {
    pub fn arm(&self, f: impl FnOnce() + Send + 'static) {
        *self.0.lock().unwrap() = Some(Box::new(f));
    }
    fn fire(&self) {
        // Taken out first: a panic here never poisons the hook's lock.
        let armed = self.0.lock().unwrap().take();
        if let Some(f) = armed {
            f();
        }
    }
}

pub struct Threaded {
    pub capacity: Capacity,
    pub host: Option<Arc<Host>>,
    pub mono: Mono,
    pub in_io: InIo,
    /// Fires inside the agent's clock read at the start of its next round.
    pub in_round: InIo,
    /// Fires inside the thread's own clock read, which it makes only to
    /// size a timed park: after its round, before it sleeps.
    pub before_park: InIo,
    pub gate: Gate,
}

impl Threaded {
    /// A clone of `limit` workers; its agent is built once `gate` opens
    /// (opened at once unless `gated`).
    pub fn new(limit: usize, gated: bool) -> Self {
        Self::with(limit, gated, |exchange, wall, mono| {
            let pools = HostPools::new(common::uid(), std::process::id(), wall);
            Agent::new(exchange, pools, mono)
        })
    }

    pub fn with(
        limit: usize,
        gated: bool,
        build: impl (FnOnce(Exchange, Wall, Ticks) -> Agent) + Send + 'static,
    ) -> Self {
        let (capacity, exchange) =
            Capacity::with_host(limit.try_into().unwrap(), 16.try_into().unwrap());
        let wake = exchange.wake();
        let (mono, in_io, gate) = (Mono::new(), InIo::default(), Gate::default());
        let (wall, in_round) = (Clock::new(), InIo::default());
        let (m, io, g, ir) = (mono.clone(), in_io.clone(), gate.clone(), in_round.clone());
        let factory: Factory = Box::new(move || {
            g.pass();
            let read = move || {
                io.fire();
                wall.now()
            };
            let ticks = move || {
                ir.fire();
                m.now()
            };
            build(exchange, Box::new(read), Box::new(ticks))
        });
        let (m, park) = (mono.clone(), InIo::default());
        let p = park.clone();
        let clock = move || {
            p.fire();
            m.now()
        };
        let host = Arc::new(Host::spawn(factory, wake, Box::new(clock)).unwrap());
        if !gated {
            gate.open();
        }
        Self {
            capacity,
            host: Some(host),
            mono,
            in_io,
            in_round,
            before_park: park,
            gate,
        }
    }

    pub fn host(&self) -> &Host {
        self.host.as_ref().unwrap()
    }

    pub fn now(&self) -> u64 {
        self.mono.now()
    }

    pub fn admit(&self) -> Admission {
        self.capacity.register().unwrap()
    }

    pub fn register(&self, a: &Admission, rt: &Runtime, config: Config) -> Submitted {
        self.host().register(a, common::worktree(rt, config))
    }

    pub fn snapshot(&self) -> Snapshot {
        self.host().snapshot()
    }

    pub fn health(&self) -> Health {
        self.host().health()
    }

    /// Waits up to `ms` of real time for `done`, checking every 5 ms.
    pub fn until(&self, ms: u64, mut done: impl FnMut(&Self) -> bool) -> bool {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            if done(self) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        done(self)
    }

    /// Offers `ask` every 25 ms (the owner's poll) until it launches
    /// locally, for at most `ms`.
    pub fn launch(
        &self,
        a: &mut Admission,
        ask: squeal_scheduler::Ask,
        files: u32,
        ms: u64,
    ) -> Option<squeal_scheduler::Tier> {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            if let Some(t) = crate::rig::launch(a, self.now(), ask, files) {
                return Some(t);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        None
    }

    /// `Host::finish`; `Err` keeps the handle.
    pub fn finish(&mut self, ms: u64) -> Result<Health, ()> {
        let host = Arc::try_unwrap(self.host.take().unwrap())
            .ok()
            .expect("one handle");
        host.finish(Duration::from_millis(ms)).map_err(|h| {
            self.host = Some(Arc::new(h));
        })
    }
}
