//! Per-worktree private hook preflight. No launch, registration or routing.
mod display;
pub use display::Ensure;

/// A stop check is necessary, never sufficient, permission to ensure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Open,
    Fresh,
    Stopped { until_start: bool },
}
