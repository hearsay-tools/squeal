//! User-owned pools.json (026 D30). Project policy can forbid use but never supply a target.
pub(crate) mod providers;
names!(LaneStart { OnDemand => "on-demand", Eager => "eager" });
names!(OnSlowDisk { Warn => "warn", Refuse => "refuse" });
mod lane;
mod load;
use crate::provider::{ProviderTraits, provider_of};
pub use lane::{disk_check_defaults, lane_of};
pub(crate) use lane::{listing, parse_lane, start};
pub use load::*;
use squeal_json::{Object, Value};
pub use squeal_policy::Kind as RemoteRunner;

names!(RemoteTier { Background => "background", Edit => "edit", Slow => "slow", Group => "group" });
names!(WhenLost { Local => "local", NotRun => "not-run" });
names!(EnvironmentMode { MatchLocal => "match-local", RemoteKey => "remote-key" });
names!(Planning { Local => "local", Remote => "remote" });
names!(Coverage { Off => "off", Remote => "remote" });

pub const REMOTE_RUNNERS: &[RemoteRunner] = &[
    RemoteRunner::Vitest,
    RemoteRunner::NodeTest,
    RemoteRunner::Pytest,
    RemoteRunner::Jest,
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiskCheck {
    pub enabled: bool,
    pub max_write_ms: f64,
    pub on_slow_disk: OnSlowDisk,
}

impl ProviderTraits {
    pub fn disk_check_defaults(&self) -> DiskCheck {
        DiskCheck {
            enabled: true,
            max_write_ms: 10.,
            on_slow_disk: self.on_slow_disk,
        }
    }
}

/// The validated entry. `keepHours` already includes the legacy `deleteUnusedHours` alias.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteLane {
    pub provider: String,
    pub provider_config: Object,
    pub target: Option<String>,
    pub runners: Vec<RemoteRunner>,
    pub lanes: Vec<RemoteTier>,
    pub planning: Planning,
    pub coverage: Coverage,
    pub environment_mode: EnvironmentMode,
    pub list_when_dormant: Option<bool>,
    pub start: Option<LaneStart>,
    pub idle_sleep_minutes: Option<f64>,
    pub keep: usize,
    pub keep_hours: f64,
    pub disk_check: DiskCheck,
    pub when_lost: WhenLost,
    pub node: String,
    pub cache: String,
}

impl RemoteLane {
    pub fn idle_sleep_minutes_of(&self, sleep_on_idle: bool) -> f64 {
        self.idle_sleep_minutes
            .unwrap_or(if sleep_on_idle { 5. } else { 0. })
    }
    pub fn start_of(&self) -> LaneStart {
        self.start
            .or_else(|| provider_of(&self.provider).map(|p| p.start))
            .unwrap_or(LaneStart::Eager)
    }
    pub fn label(&self) -> &str {
        self.target.as_deref().unwrap_or(&self.provider)
    }
}

pub(crate) fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Real(n) => Some(*n),
        Value::Int(n) => Some(*n as f64),
        _ => None,
    }
}

pub(crate) fn whole(v: &Value) -> Option<usize> {
    number(v)
        .filter(|n| n.fract() == 0. && *n >= 0.)
        .map(|n| n as usize)
}

pub(crate) fn other(c: &Object, keys: &[&str]) -> Option<String> {
    c.iter()
        .map(|(k, _)| k)
        .find(|k| !k.as_str().is_some_and(|s| keys.contains(&s)))
        .map(|k| k.to_string_lossy().into_owned())
}

fn known(c: &Object, keys: &[&str]) -> Result<(), String> {
    if let Some(k) = other(c, keys) {
        Err(format!("has unknown key \"{k}\""))
    } else {
        Ok(())
    }
}
