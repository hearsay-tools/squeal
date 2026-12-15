//! A share owns one replacement budget. Each machine owns its disk verdict and
//! any outstanding removal, across idle sleeps (026 D11, D15.3 and D15.5).
use crate::{
    disk_check::{DiskProbe, DiskVerdict, judge_disk},
    settings::{DiskCheck, OnSlowDisk},
};

pub const DISK_RECHECK_MS: i64 = 5 * 60_000;
pub const REPLACEMENT_BUDGET: Budget = Budget {
    count: 2,
    window_ms: 60 * 60_000,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskRefusal {
    pub text: String,
    pub recheck_at: i64,
}
impl std::fmt::Display for DiskRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}
impl std::error::Error for DiskRefusal {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub count: usize,
    pub window_ms: i64,
}
pub struct ReplacementBudget {
    limit: Budget,
    check_ms: i64,
    spent: Vec<i64>,
}

pub fn replacement_budget(limit: Budget, check_ms: i64) -> ReplacementBudget {
    ReplacementBudget {
        limit,
        check_ms,
        spent: vec![],
    }
}
impl Default for ReplacementBudget {
    fn default() -> Self {
        replacement_budget(REPLACEMENT_BUDGET, DISK_RECHECK_MS)
    }
}
impl ReplacementBudget {
    pub fn refusal(&mut self, at: i64) -> Option<String> {
        let Budget { count, window_ms } = self.limit;
        self.spent.retain(|t| at.saturating_sub(*t) < window_ms);
        if self
            .spent
            .last()
            .is_some_and(|last| at.saturating_sub(*last) < self.check_ms)
        {
            return Some("it replaced a slow machine at this check".into());
        }
        if self.spent.len() < count {
            return None;
        }
        let window = match window_ms {
            3_600_000 => "hour".into(),
            ms if ms % 3_600_000 == 0 => format!("{} hours", ms / 3_600_000),
            ms => format!("{} min", squeal_json::number(ms as f64 / 60_000.)),
        };
        Some(format!(
            "{} of {count} replacements for a slow disk in the last {window} spent",
            self.spent.len()
        ))
    }
    pub fn spend(&mut self, at: i64) {
        self.spent.push(at);
    }
}

/// Offer only on the current, held machine when the provider permits replacement
/// and the machine sleeps on idle. The callback closes the master and releases
/// for `worktree-removed`. A failed attempt still consumes budget.
pub struct Replacement<'a> {
    pub budget: &'a mut ReplacementBudget,
    pub remove: &'a mut dyn FnMut() -> Result<(), String>,
}

#[derive(Debug, PartialEq)]
pub enum DiskDecision {
    Cached,
    /// A reconnect before the next measurement: refuse without another log or note.
    Held(DiskRefusal),
    /// A warning or an unmeasured disk does not refuse a connect. Keep the
    /// observation so the caller can log it or clear a previous warning.
    Proceed(DiskVerdict),
    Refused {
        refusal: DiskRefusal,
        kept: Option<String>,
    },
    FreshMachine {
        text: String,
    },
}

#[derive(Default)]
pub struct DiskRecheck {
    verdict: Option<Result<(), DiskRefusal>>,
    unremoved: bool,
}
impl DiskRecheck {
    /// A new incarnation of this same machine. A failed removal survives the
    /// sleep until a later measurement clears it or exit claims the machine.
    pub fn wake(&mut self) {
        self.verdict = None;
    }

    pub fn check(
        &mut self,
        check: DiskCheck,
        now: impl Fn() -> i64,
        probe: impl FnOnce() -> Result<DiskProbe, String>,
        replacement: Option<Replacement<'_>>,
    ) -> DiskDecision {
        match &self.verdict {
            Some(Ok(())) => return DiskDecision::Cached,
            Some(Err(refusal)) if now() < refusal.recheck_at => {
                return DiskDecision::Held(refusal.clone());
            }
            _ => {}
        }
        let verdict = judge_disk(check, probe);
        match verdict {
            DiskVerdict::Unmeasured(_) => return DiskDecision::Proceed(verdict),
            DiskVerdict::Slow { text, .. } if check.on_slow_disk == OnSlowDisk::Refuse => {
                return self.refuse(text, now(), replacement);
            }
            DiskVerdict::Healthy(_) | DiskVerdict::Skipped => self.unremoved = false,
            DiskVerdict::Slow { .. } => {}
        }
        self.verdict = Some(Ok(()));
        DiskDecision::Proceed(verdict)
    }

    fn refuse(
        &mut self,
        text: String,
        at: i64,
        replacement: Option<Replacement<'_>>,
    ) -> DiskDecision {
        let mut kept = None;
        if let Some(Replacement { budget, remove }) = replacement {
            kept = budget.refusal(at);
            if kept.is_none() {
                budget.spend(at);
                match remove() {
                    Ok(()) => {
                        *self = Self::default();
                        return DiskDecision::FreshMachine { text };
                    }
                    Err(why) => {
                        self.unremoved = true;
                        kept = Some(format!("not removed, kept and refused: {why}"));
                    }
                }
            }
        }
        let refusal = DiskRefusal {
            text,
            recheck_at: at.saturating_add(DISK_RECHECK_MS),
        };
        self.verdict = Some(Err(refusal.clone()));
        DiskDecision::Refused { refusal, kept }
    }

    /// Only NotPending permits ordinary daemon-exit release. Never act on a
    /// remembered lease: another worktree may have claimed it during sleep.
    pub fn remove_at_exit(self, fence: &mut impl RemovalFence) -> Result<ExitRemoval, ExitError> {
        if !self.unremoved {
            return Ok(ExitRemoval::NotPending);
        }
        let Some(claim) = fence.claim_removal().map_err(ExitError::Claim)? else {
            return Ok(ExitRemoval::NotClaimed);
        };
        fence.remove().map_err(ExitError::Removal)?;
        fence.forget_claim(claim).map_err(ExitError::Forget)?;
        Ok(ExitRemoval::Removed)
    }
}

/// Adapter for the machine's share lease. Atomically claim this machine as
/// deleting only if still ours (or unleased with our worktree last). Forget
/// that exact claim only after successful removal; otherwise prune owns it.
pub trait RemovalFence {
    type Claim;
    fn claim_removal(&mut self) -> Result<Option<Self::Claim>, String>;
    fn remove(&mut self) -> Result<(), String>;
    fn forget_claim(&mut self, claim: Self::Claim) -> Result<(), String>;
}
#[derive(Debug, PartialEq, Eq)]
pub enum ExitRemoval {
    NotPending,
    NotClaimed,
    Removed,
}
#[derive(Debug, PartialEq, Eq)]
pub enum ExitError {
    Claim(String),
    Removal(String),
    Forget(String),
}
