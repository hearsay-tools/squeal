//! The host agent's synchronous core (row 032-378): one scheduler
//! `Exchange` (032-365) joined to `HostPools` (032-363) on the calling
//! thread. A round polls the bridge, settles releases, withdrawals, claims,
//! shrinks, CPU and quiet demand, then looks, then keeps the marks fresh,
//! and names the next monotonic deadline. With [`Agent::with_cpu`] it also
//! drives the clone's one CPU split (row 032-388). No thread, timer,
//! settings or production wiring here. See `agent/NOTES.md`.

mod cadence;
mod cpu;
mod looks;
mod notices;
mod register;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use squeal_scheduler::capacity::host::{Ask, MARK_REFRESH_MS, QUIET_DEMAND_WRITE_MS};
use squeal_scheduler::capacity::{Exchange, Root, Stats};

use super::cpu::{CloneSplit, Share};
use super::{Edit, HostPools, Incarnation, Io, Lease, Worktree};

pub use cadence::Weight;
pub use register::limits_of;

/// A live refused demand looks again this long after its last look
/// (TS's waiter recheck), or at once when capacity in its directory grew.
pub const RECHECK_MS: u64 = 2_000;
/// A nonzero quiet count is rewritten this often while unchanged.
pub const QUIET_MS: u64 = QUIET_DEMAND_WRITE_MS as u64;
/// Ticking pools restate their marks this often.
pub const REFRESH_MS: u64 = MARK_REFRESH_MS as u64;

/// Where a root stands with the driver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Registered: its demands look.
    Served,
    /// The daemon has not registered it yet; its demands wait unanswered.
    Unregistered,
    /// The same worktree id is live in the same directory with other
    /// settings. Its demands stay pending, never Busy or Failed; it
    /// registers again after a retirement and every `RECHECK_MS`.
    Conflict,
    /// The directory is refused (not this user's private directory) or now
    /// resolves elsewhere. Its demands stay pending: no ungranted access on
    /// an identity conflict. Looked at again every `RECHECK_MS`.
    Closed(String),
    /// The directory failed with I/O at registration: its demands run on
    /// clone accounting (C10). Registers again every `RECHECK_MS`.
    Failed(String),
}

/// One round's outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Round {
    /// The monotonic time the round polled at.
    pub now: u64,
    /// When the next round is due without a wake; `None`: only a wake.
    pub next: Option<u64>,
}

/// The agent's own counts, for cadence checks beside `Io` and `Stats`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub rounds: u64,
    /// Driver `acquire` calls.
    pub looks: u64,
    /// Of those, looks again at a refused or pending demand.
    pub rechecks: u64,
    pub staged: u64,
    pub busy: u64,
    /// Pool I/O failures answered `Failed`.
    pub failed: u64,
    /// Looks that stayed pending: a moved or refused directory.
    pub closed: u64,
    /// Stages whose demand ended during the look: released at once.
    pub stale_stages: u64,
    pub stale_refusals: u64,
    pub registrations: u64,
    pub refreshes: u64,
    pub quiet_writes: u64,
}

/// A demand the agent still has to look at again.
#[derive(Clone, Copy, Debug)]
struct Wait {
    ask: Ask,
    /// Monotonic ms of its next look; 0 for at once.
    due: u64,
}

enum Reg {
    Unregistered,
    Live(Incarnation),
    /// Kept to register again; its CPU sources survive, with their share.
    Waiting {
        worktree: Box<Worktree>,
        share: Option<Share>,
        retry: u64,
    },
}

struct Served {
    reg: Reg,
    standing: Standing,
    /// Demands not yet answered, by generation.
    unanswered: BTreeMap<u64, Wait>,
    /// Live demands answered `Busy`, by generation.
    refused: BTreeMap<u64, Wait>,
    /// The driver's waiting generation for this incarnation: the last
    /// `Busy` look, until that generation stages or is withdrawn.
    last_busy: Option<u64>,
    edit: Option<Edit>,
    running: usize,
    quiet: usize,
    quiet_at: u64,
}

impl Served {
    fn new(reg: Reg, standing: Standing) -> Self {
        Self {
            reg,
            standing,
            unanswered: BTreeMap::new(),
            refused: BTreeMap::new(),
            last_busy: None,
            edit: None,
            running: 0,
            quiet: 0,
            quiet_at: 0,
        }
    }

    fn inc(&self) -> Option<Incarnation> {
        match self.reg {
            Reg::Live(inc) => Some(inc),
            _ => None,
        }
    }
}

struct Token {
    root: Root,
    lease: Lease,
    ask: Ask,
    claimed: bool,
}

/// The host agent: the clone's one `Exchange` and its `HostPools`, and
/// with [`Agent::with_cpu`] the clone's one CPU split. The split is not
/// `Send`, so neither is the agent: build it on the thread that runs it.
pub struct Agent {
    exchange: Exchange,
    pools: HostPools,
    /// The clone's monotonic ms, the origin owners pass as `now`.
    mono: Box<dyn Fn() -> u64 + Send>,
    served: BTreeMap<Root, Served>,
    tokens: BTreeMap<u64, Token>,
    next_token: u64,
    refresh_at: Option<u64>,
    /// Directories where capacity grew during the last round's looks.
    prompted: BTreeSet<PathBuf>,
    counts: Counts,
    cpu: Option<cpu::Cpu>,
}

impl Agent {
    /// `pools` keeps its own wall clock for marks; `mono` decides interest,
    /// rechecks and cadence. The two are never compared.
    pub fn new(exchange: Exchange, pools: HostPools, mono: Box<dyn Fn() -> u64 + Send>) -> Self {
        Self {
            exchange,
            pools,
            mono,
            served: BTreeMap::new(),
            tokens: BTreeMap::new(),
            next_token: 0,
            refresh_at: None,
            prompted: BTreeSet::new(),
            counts: Counts::default(),
            cpu: None,
        }
    }

    /// As [`Agent::new`], with the clone's one CPU split, made on the agent
    /// thread. The agent then gives every registered worktree its readers,
    /// keeps one share per resolved pool, weighs it with the pool's
    /// executing workers and samples once per round before any driver call.
    pub fn with_cpu(
        exchange: Exchange,
        pools: HostPools,
        mono: Box<dyn Fn() -> u64 + Send>,
        split: CloneSplit,
    ) -> Self {
        let mut agent = Self::new(exchange, pools, mono);
        agent.cpu = Some(cpu::Cpu::new(split));
        agent
    }

    /// One synchronous round. See `agent/NOTES.md` for its order.
    pub fn round(&mut self) -> Round {
        self.counts.rounds += 1;
        let now = (self.mono)();
        self.sample();
        let mut grew = std::mem::take(&mut self.prompted);
        self.settle(now, &mut grew);
        self.reweigh();
        self.retry(now);
        self.look_all(&grew);
        self.reweigh();
        let now_after = (self.mono)().max(now);
        self.keep_fresh(now_after);
        Round {
            now,
            next: self.next(now_after),
        }
    }

    /// Sleeps until an owner records work or `timeout` passes.
    pub fn wait(&mut self, timeout: Duration) -> bool {
        self.exchange.wait(timeout)
    }

    pub fn standing(&self, root: Root) -> Option<Standing> {
        self.served.get(&root).map(|s| s.standing.clone())
    }

    /// The driver incarnation serving `root`, while served.
    pub fn incarnation(&self, root: Root) -> Option<Incarnation> {
        self.served.get(&root)?.inc()
    }

    /// The driver lease behind a bridge token.
    pub fn lease(&self, token: u64) -> Option<Lease> {
        self.tokens.get(&token).map(|t| t.lease)
    }

    pub fn pools(&self) -> &HostPools {
        &self.pools
    }

    /// How many times the CPU split read its source; `None` without one.
    pub fn cpu_samples(&self) -> Option<u64> {
        self.cpu.as_ref().map(|c| c.split.samples())
    }

    pub fn counts(&self) -> Counts {
        self.counts
    }

    pub fn io(&self) -> Io {
        self.pools.io()
    }

    pub fn stats(&self) -> Stats {
        self.exchange.stats()
    }

    /// Roots, demands and tokens the agent keeps (a bound check).
    pub fn tracked(&self) -> usize {
        let demands: usize = (self.served.values())
            .map(|s| 1 + s.unanswered.len() + s.refused.len())
            .sum();
        demands + self.tokens.len()
    }

    fn dir_of(&self, root: Root) -> Option<PathBuf> {
        let inc = self.served.get(&root)?.inc()?;
        self.pools.dir(inc).map(|d| d.to_path_buf())
    }
}
