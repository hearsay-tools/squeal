//! `settingsOf` (`work.ts`, 011 C10): the daemon's own `squeal.config.json`, through the loader
//! that never throws, as its timers resolve the exits (`daemonExits`, spec 026 D2.2).

use std::path::Path;

pub use squeal_policy::worktree_exits as daemon_exits;
use squeal_policy::{LoadedPolicy, load_policy};

use crate::model::sql::number_of;

/// `DaemonSettings`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DaemonSettings {
    pub idle_exit_minutes: f64,
    pub unused_exit_minutes: f64,
    /// `runner.timeoutMs`; `Infinity` for `null`, no limit.
    pub timeout_ms: f64,
}

/// `settingsOf(root)`: `DEFAULT_POLICY` without a root.
pub fn settings_of(root: Option<&str>) -> DaemonSettings {
    let policy = match root {
        None => LoadedPolicy::defaults().policy,
        Some(root) => load_policy(Path::new(root)).policy,
    };
    let (idle_exit_minutes, unused_exit_minutes) = daemon_exits(&policy);
    let timeout_ms = policy
        .get("runner")
        .and_then(|r| r.get("timeoutMs"))
        .and_then(number_of)
        .unwrap_or(f64::INFINITY);
    DaemonSettings {
        idle_exit_minutes,
        unused_exit_minutes,
        timeout_ms,
    }
}
