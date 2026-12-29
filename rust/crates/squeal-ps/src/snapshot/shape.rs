//! `shape.ts` (spec 014 D8): the versioned shape `squeal ps --json` prints. A value `ps` could
//! not read is `None` (`null`) and `unknown` names it. Each struct's fields are in the order
//! TypeScript builds its object, which is the order `json.rs` writes them.

use squeal_json::JsString;

use crate::model::checkouts::{PsCheckout, PsFlag};
use crate::model::containers::PsContainer;
use crate::model::held_commands::PsHeldCommand;
use crate::model::host::{PsHost, PsPool};
use crate::model::measure::{CostSum, ProcessCost, Skipped};
use crate::model::types::{PsCheckpoint, PsTier, PsUnknown};
use crate::model::worktrees::ServedWorktree;

use super::machines::PsMachine;
use super::model::{PsFileFlag, PsOrphan, PsUnflaggedFiles};

/// `PS_SHAPE_VERSION`.
pub const PS_SHAPE_VERSION: f64 = 1.0;

/// `PsSnapshot`, as `takeSnapshot` gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct PsSnapshot {
    pub at: f64,
    pub sample_ms: f64,
    pub platform: &'static str,
    pub memory: &'static str,
    pub host: PsHost,
    pub squeal: PsSqueal,
    pub repositories: Vec<PsRepository>,
    pub held_commands: Vec<PsHeldCommand>,
    pub orphans: Vec<PsOrphan>,
    pub files: Vec<PsFileFlag>,
    /// With `--full`.
    pub unflagged_files: Option<Vec<PsUnflaggedFiles>>,
    pub flags: f64,
    pub unknown: Vec<PsUnknown>,
    pub checkouts: Vec<PsCheckout>,
    pub store_processes: Vec<crate::model::store_processes::PsStoreProcess>,
    /// `None` where no lister was given: the key is left out.
    pub containers: Option<Vec<PsContainer>>,
}

/// `PsSqueal`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsSqueal {
    pub daemons: f64,
    pub test_processes: f64,
    pub cpu_pct: Option<f64>,
    pub cpu_share: Option<f64>,
    pub private_bytes: Option<f64>,
    pub memory_share: Option<f64>,
    pub swap_bytes: Option<f64>,
    pub skipped: Skipped,
    pub pool: PsPool,
}

/// `PsRepository`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsRepository {
    pub common_dir: Option<String>,
    pub current: bool,
    pub cpu_pct: Option<f64>,
    pub private_bytes: Option<f64>,
    pub swap_bytes: Option<f64>,
    pub skipped: Skipped,
    pub daemons: Vec<PsDaemon>,
}

/// `costOf`: the four values of a cost a shape keeps, each `None` for no cost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost {
    pub cpu_pct: Option<f64>,
    pub cpu_ms: Option<f64>,
    pub private_bytes: Option<f64>,
    pub swap_bytes: Option<f64>,
}

impl Cost {
    pub fn of(cost: Option<&ProcessCost>) -> Self {
        match cost {
            None => Self {
                cpu_pct: None,
                cpu_ms: None,
                private_bytes: None,
                swap_bytes: None,
            },
            Some(c) => Self {
                cpu_pct: c.cpu_pct,
                cpu_ms: Some(c.cpu_ms),
                private_bytes: c.private_bytes,
                swap_bytes: c.swap_bytes,
            },
        }
    }
}

/// `PsDaemon`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsDaemon {
    pub pid: f64,
    pub phase: &'static str,
    pub state: String,
    pub worktree_id: Option<String>,
    pub root: Option<String>,
    pub version: Option<String>,
    pub harness: Option<String>,
    pub started_at: Option<f64>,
    pub cost: Cost,
    pub permits: Option<f64>,
    pub work: PsWork,
    pub consumers: Vec<PsConsumer>,
    pub processes: Vec<PsTestProcess>,
    pub flags: Vec<PsFlag>,
    /// `None` where the key is left out: it has no runner host.
    pub hosts: Option<Vec<PsRunnerHost>>,
    /// Only a native clone daemon has the key `worktrees`: what it serves, `null` when that
    /// cannot be read. Its `worktree_id` stays `None`, and its `work` is the sum.
    pub worktrees: Option<Option<Vec<ServedWorktree>>>,
}

/// `PsWork`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsWork {
    pub pending: Option<f64>,
    pub on_request: Option<f64>,
    pub running: Option<f64>,
    pub tiers: Vec<PsTier>,
    pub checkpoints: Vec<PsCheckpoint>,
    pub departed_at: Option<f64>,
    pub drain_left_ms: Option<f64>,
    pub last_used_at: Option<f64>,
}

/// `PsConsumer`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsConsumer {
    pub harness_pid: Option<f64>,
    pub alive: Option<bool>,
    pub version: Option<JsString>,
}

/// `PsTestProcess`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsTestProcess {
    pub pid: f64,
    pub lane: Option<String>,
    pub runner: Option<String>,
    pub run_id: Option<String>,
    pub files: Option<Vec<String>>,
    pub escaped: bool,
    pub cost: Cost,
    pub nice: f64,
    pub started_at: Option<f64>,
    pub descendants: PsDescendants,
    pub flags: Vec<PsFlag>,
}

/// `PsDescendants`: `count`, the sum's values and `skipped`, and the list with `--full`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsDescendants {
    pub count: f64,
    pub sum: CostSum,
    pub list: Option<Vec<PsDescendant>>,
}

/// `PsDescendant`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsDescendant {
    pub pid: f64,
    pub comm: JsString,
    pub cost: Cost,
}

/// `PsRunnerHost`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsRunnerHost {
    pub pid: f64,
    pub runner: Option<String>,
    pub target: Option<String>,
    pub machine: Option<PsMachine>,
    pub started_at: Option<f64>,
    pub cost: Cost,
}
