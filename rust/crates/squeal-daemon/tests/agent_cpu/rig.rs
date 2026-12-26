//! An agent with a CPU split over a fake meter, a fresh `Capacity`, and a
//! monotonic and a wall clock the test moves together.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use std::path::Path;

use squeal_daemon::host_pool::agent::{Agent, REFRESH_MS, Round, Standing};
use squeal_daemon::host_pool::cpu::{CloneSource, CloneSplit};
use squeal_daemon::host_pool::{HostPools, Worktree};
use squeal_presence::host::HostEnv;
use squeal_presence::host::pool::{ExecMark, PoolMark, write_mark};
use squeal_scheduler::capacity::host::Config;
use squeal_scheduler::capacity::{Admission, Capacity};
use squeal_scheduler::*;

use crate::common::{self, Clock, Runtime};
use crate::meter::{Fake, Meter};

pub use crate::meter::Src;

pub struct Rig {
    pub capacity: Capacity,
    pub agent: Agent,
    mono: Arc<AtomicU64>,
    pub wall: Clock,
    meter: Arc<Mutex<Meter>>,
    /// Reads of the source, including the split's first.
    pub reads: Arc<AtomicU64>,
}

impl Rig {
    /// A clone of 16 workers whose tree and host use `tree` and `host`
    /// cores until set otherwise.
    pub fn new(src: Src, tree: f64, host: f64) -> Self {
        let (capacity, exchange) =
            Capacity::with_host(16.try_into().unwrap(), 16.try_into().unwrap());
        let mono = Arc::new(AtomicU64::new(1_000));
        let wall = Clock::new();
        let w = wall.clone();
        let pools = HostPools::new(common::uid(), std::process::id(), Box::new(move || w.now()));
        let meter = Arc::new(Mutex::new(Meter {
            at: 1_000,
            tree: 0.0,
            host: 0.0,
            rates: (Some(tree), Some(host)),
        }));
        let reads = Arc::new(AtomicU64::new(0));
        let source: Option<Box<dyn CloneSource>> = (src != Src::None).then(|| {
            Box::new(Fake {
                mono: mono.clone(),
                meter: meter.clone(),
                has_host: src == Src::Both,
                last: None,
                reads: reads.clone(),
            }) as Box<dyn CloneSource>
        });
        let m = mono.clone();
        let split = CloneSplit::new(source, Box::new(move || m.load(Ordering::SeqCst) as f64));
        let m = mono.clone();
        let agent = Agent::with_cpu(
            exchange,
            pools,
            Box::new(move || m.load(Ordering::SeqCst)),
            split,
        );
        Self {
            capacity,
            agent,
            mono,
            wall,
            meter,
            reads,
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

    /// From now on the tree and the host use these cores (`None`: unreadable).
    pub fn set(&self, tree: Option<f64>, host: Option<f64>) {
        let mut m = self.meter.lock().unwrap();
        m.accrue(self.now());
        m.rates = (tree, host);
    }

    pub fn reads(&self) -> u64 {
        self.reads.load(Ordering::SeqCst)
    }

    pub fn admit(&self) -> Admission {
        self.capacity.register().unwrap()
    }

    pub fn register(&mut self, a: &Admission, rt: &Runtime, config: Config) -> Standing {
        (self.agent)
            .register(a.root(), common::worktree(rt, config))
            .expect("the admission is live")
    }

    /// Registers `a` with the pool directory under `runtime`, which may be
    /// unusable (the registration then waits and retries).
    pub fn register_at(&mut self, a: &Admission, runtime: &Path, config: Config) -> Standing {
        let worktree = Worktree {
            env: HostEnv {
                xdg_runtime_dir: Some(runtime.to_string_lossy().into_owned()),
                xdg_config_home: None,
                home: None,
            },
            config,
            tree: None,
            host: None,
        };
        (self.agent)
            .register(a.root(), worktree)
            .expect("the admission is live")
    }

    pub fn round(&mut self) -> Round {
        self.agent.round()
    }

    /// The 10 s refresh: every ticking pool reads its tree again.
    pub fn refresh(&mut self) {
        self.advance(REFRESH_MS);
        let before = self.agent.counts().refreshes;
        self.round();
        assert_eq!(
            self.agent.counts().refreshes,
            before + 1,
            "a refresh is due"
        );
    }

    /// The split's last weights, by worktree id.
    pub fn weighed(&self) -> Vec<(String, usize)> {
        (self.agent.weighed().into_iter())
            .map(|w| (w.id, w.workers))
            .collect()
    }
}

/// 16 CPUs (ceiling 12), 15 slots: a backlog look's grant is 12 less the
/// gated cores, so 4 cores grant 8, 6 grant 6 and 8 grant 4.
pub fn config(id: &str) -> Config {
    Config {
        id: id.into(),
        host_slots: 15,
        cpus: 16,
        background_share: 0.75,
        project: None,
        log: false,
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

pub fn backlog(want: usize) -> Ask {
    ask(Kind::Backlog, want, 1)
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

/// One planner turn that offers `ask` and launches `local` of what it got
/// (all of it when `None`); the workers it claimed.
pub fn launch(a: &mut Admission, now: u64, ask: Ask, local: Option<usize>) -> usize {
    let mut turn = a.turn(now);
    let workers = turn.offer(ask).map_or(0, |g| g.workers);
    if workers == 0 {
        turn.finish(None);
        return 0;
    }
    let n = local.unwrap_or(workers);
    let running = tier(ask.kind, Allocation::Local(n), n as u32);
    turn.finish(Some(&running));
    workers
}

/// An edit that runs unleased on `files` files.
pub fn edit(a: &mut Admission, now: u64, files: u32) {
    let edit = tier(Kind::Edit, Allocation::Unleased, files);
    a.turn(now).finish(Some(&edit));
}

/// The exact ack: the next observation has no active tier.
pub fn ack(a: &mut Admission, now: u64) {
    a.turn(now).interrupted(None);
}

/// The mark file's `cores`, `None` when absent or without them.
pub fn cores(rt: &Runtime, id: &str) -> Option<f64> {
    let text = std::fs::read_to_string(rt.mark_path(id)).ok()?;
    PoolMark::parse(&text)?.cores
}

/// Marks state `cores` to two decimals.
pub fn near(got: Option<f64>, want: f64) -> bool {
    got.is_some_and(|g| (g - want).abs() <= 0.005 + 1e-9)
}

/// A new admission of worktree `id` asks for a backlog grant of `want`:
/// the workers its launch claims. The admission then drops.
pub fn demand(rig: &mut Rig, rt: &Runtime, id: &str, want: usize) -> usize {
    demand_at(rig, &rt.0, id, want)
}

/// As [`demand`], with the pool directory under `runtime`.
pub fn demand_at(rig: &mut Rig, runtime: &Path, id: &str, want: usize) -> usize {
    let mut c = rig.admit();
    assert_eq!(rig.register_at(&c, runtime, config(id)), Standing::Served);
    offer(&mut c, rig.now(), backlog(want));
    rig.round();
    launch(&mut c, rig.now(), backlog(want), None)
}

/// Another process's mark: `grant` permits and its `cores`.
pub fn foreign(rt: &Runtime, id: &str, grant: u64, cores: Option<f64>) {
    write_mark(&rt.pool(), &holder(id, grant, cores)).unwrap();
}

/// An exec holder (`squeal exec`) of one permit without `cores`.
pub fn exec_holder(rt: &Runtime) {
    let mut exec = holder("exec.0123456789abcdef", 1, None);
    exec.exec = Some(ExecMark {
        pid: 1,
        permit_index: Some(14),
        worktree_id: "w".into(),
        command: "npm test".into(),
    });
    write_mark(&rt.pool(), &exec).unwrap();
}

fn holder(id: &str, grant: u64, cores: Option<f64>) -> PoolMark {
    PoolMark {
        id: id.into(),
        want: grant,
        grant,
        since: None,
        project: None,
        slow: false,
        least: None,
        cores,
        background: Some(0),
        exec: None,
    }
}
