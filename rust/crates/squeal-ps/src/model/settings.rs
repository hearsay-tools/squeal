//! `settingsOf` (`work.ts`, 011 C10): the daemon's own `squeal.config.json`, through the loader
//! that never throws, as its timers resolve the exits (`daemonExits`, spec 026 D2.2).

use std::path::Path;

use squeal_json::{Object, Value};
use squeal_policy::{LoadedPolicy, keying_deferred, load_policy};

use crate::model::sql::number_of;

/// `EDIT_FREE_UNUSED_EXIT_MINUTES` (`daemon/policy.ts`).
const EDIT_FREE_UNUSED_EXIT_MINUTES: f64 = 2.0;
/// `DEFAULT_POLICY.daemon`.
const DEFAULT_IDLE: f64 = 60.0;
const DEFAULT_UNUSED: f64 = 30.0;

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

/// `daemonExits(policy)`: a bound the file does not set, at its default, under a policy that
/// defers every runner's keying, is derived: unused 2 minutes, idle no longer than unused.
pub fn daemon_exits(policy: &Object) -> (f64, f64) {
    let daemon = policy.get("daemon");
    let value = |key: &str| daemon.and_then(|d| d.get(key)).and_then(number_of);
    let set = |key: &str| {
        daemon
            .and_then(|d| d.get("set"))
            .and_then(|s| s.get(key))
            .and_then(Value::as_bool)
            == Some(true)
    };
    let idle = value("idleExitMinutes").unwrap_or(f64::NAN);
    let unused = value("unusedExitMinutes").unwrap_or(f64::NAN);
    // A settled policy holds no glob that fails to compile, so `resolveGroups` never throws here.
    let deferred = || keying_deferred(policy).unwrap_or(false);
    let derive = |key: &str, v: f64, default: f64| !set(key) && v == default && deferred();
    let unused_exit = if derive("unusedExitMinutes", unused, DEFAULT_UNUSED) {
        EDIT_FREE_UNUSED_EXIT_MINUTES
    } else {
        unused
    };
    let idle_exit = if derive("idleExitMinutes", idle, DEFAULT_IDLE) {
        crate::js::js_min(idle, unused_exit)
    } else {
        idle
    };
    (idle_exit, unused_exit)
}
