//! The agent over a fresh `Capacity`, a monotonic clock and a wall clock
//! the test moves together, and a hook that runs inside a look's I/O.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use squeal_daemon::host_pool::HostPools;
use squeal_daemon::host_pool::agent::{Agent, Round, Standing};
use squeal_scheduler::capacity::host::Config;
use squeal_scheduler::capacity::{Admission, Capacity};
use squeal_scheduler::*;

use crate::common::{self, Clock, Runtime};

type Hook = Arc<Mutex<VecDeque<Box<dyn FnOnce() + Send>>>>;

pub struct Rig {
    pub capacity: Capacity,
    pub agent: Agent,
    mono: Arc<AtomicU64>,
    pub wall: Clock,
    hook: Hook,
}

impl Rig {
    /// A clone of `limit` workers with a host agent.
    pub fn new(limit: usize) -> Self {
        let (capacity, exchange) =
            Capacity::with_host(limit.try_into().unwrap(), 16.try_into().unwrap());
        let mono = Arc::new(AtomicU64::new(1_000));
        let wall = Clock::new();
        let hook: Hook = Arc::default();
        let (w, h) = (wall.clone(), hook.clone());
        let read = move || {
            let next = h.lock().unwrap().pop_front();
            if let Some(f) = next {
                f();
            }
            w.now()
        };
        let pools = HostPools::new(common::uid(), std::process::id(), Box::new(read));
        let m = mono.clone();
        let agent = Agent::new(exchange, pools, Box::new(move || m.load(Ordering::SeqCst)));
        Self {
            capacity,
            agent,
            mono,
            wall,
            hook,
        }
    }

    pub fn now(&self) -> u64 {
        self.mono.load(Ordering::SeqCst)
    }

    /// Moves both clocks.
    pub fn advance(&self, ms: u64) {
        self.mono.fetch_add(ms, Ordering::SeqCst);
        self.wall.advance(ms as i64);
    }

    /// At the driver's next wall-clock read (inside the next look), moves
    /// both clocks by `delay` and runs `f`: an owner acting during slow I/O.
    pub fn during_io(&self, delay: u64, f: impl FnOnce() + Send + 'static) {
        let (mono, wall) = (self.mono.clone(), self.wall.clone());
        self.hook.lock().unwrap().push_back(Box::new(move || {
            mono.fetch_add(delay, Ordering::SeqCst);
            wall.advance(delay as i64);
            f();
        }));
    }

    pub fn admit(&self) -> Admission {
        self.capacity.register().unwrap()
    }

    pub fn register(&mut self, a: &Admission, rt: &Runtime, config: Config) -> Standing {
        (self.agent)
            .register(a.root(), common::worktree(rt, config))
            .expect("the admission is live")
    }

    pub fn round(&mut self) -> Round {
        self.agent.round()
    }

    /// Moves time by `ms` in 100 ms steps, renewing with `renew` and
    /// running the agent at each step.
    pub fn hold(&mut self, ms: u64, mut renew: impl FnMut(u64)) {
        let end = self.now() + ms;
        while self.now() < end {
            self.advance(100);
            renew(self.now());
            self.settle();
        }
    }

    /// Rounds until none is due now (a few at most).
    pub fn settle(&mut self) -> Round {
        let mut round = self.round();
        for _ in 0..8 {
            if round.next.is_some_and(|n| n <= self.now()) {
                round = self.round();
            } else {
                break;
            }
        }
        round
    }
}

pub fn ask(kind: Kind, want: usize, least: usize) -> Ask {
    Ask {
        lane: Lane(0),
        kind,
        want,
        least,
        pool: PoolAsk::of(kind),
    }
}

pub fn work(path: u32) -> Work {
    Work::new(
        FileId { project: 0, path },
        format!("key-{path}"),
        1,
        Lane(0),
    )
}

pub fn tier(kind: Kind, allocation: Allocation, files: u32) -> Tier {
    Tier {
        id: RunId(1),
        lane: Lane(0),
        kind,
        files: (0..files).map(|p| work(p).id).collect(),
        allocation,
        started_at: 0,
        estimated_end: 0.0,
        deadline: None,
        pool: PoolAsk::of(kind),
        many: false,
    }
}

/// One planner turn that offers `ask` and launches nothing.
pub fn offer(a: &mut Admission, now: u64, ask: Ask) -> Option<Grant> {
    let mut turn = a.turn(now);
    let grant = turn.offer(ask);
    turn.finish(None);
    grant
}

/// One planner turn that offers `ask` and launches locally what it got.
pub fn launch(a: &mut Admission, now: u64, ask: Ask, files: u32) -> Option<Tier> {
    let mut turn = a.turn(now);
    let workers = turn.offer(ask).map_or(0, |g| g.workers);
    if workers == 0 {
        turn.finish(None);
        return None;
    }
    let running = tier(ask.kind, Allocation::Local(workers), files);
    turn.finish(Some(&running));
    Some(running)
}

/// The exact ack: the next observation has no active tier.
pub fn ack(a: &mut Admission, now: u64) {
    a.turn(now).interrupted(None);
}

pub fn backlog(want: usize) -> Ask {
    ask(Kind::Backlog, want, 1)
}

pub fn config(id: &str, slots: usize) -> Config {
    common::config(id, slots)
}

/// The mark's `want`, `grant` and `since`.
pub fn mark(rt: &Runtime, id: &str) -> Option<(i64, i64, i64)> {
    let json = common::mark_json(rt, id)?;
    let num = |k: &str| json[k].as_i64().unwrap_or(-1);
    Some((num("want"), num("grant"), num("since")))
}
