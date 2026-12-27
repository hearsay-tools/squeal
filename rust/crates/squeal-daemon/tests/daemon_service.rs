#[cfg(all(feature = "daemon-allocator", feature = "dev-harness"))]
use squeal_daemon as daemon;
mod allocator;
mod common;
mod invocation;
#[path = "common/isolation.rs"]
mod isolation;
#[allow(dead_code)]
#[path = "common/late.rs"]
mod late;
mod launch;
mod native_caller;
mod pair;
#[path = "common/poll.rs"]
mod poll;
mod service;
mod socket;
#[cfg(all(feature = "daemon-allocator", feature = "dev-harness"))]
#[path = "common/settings.rs"]
mod test_settings;

// Shutdown probes also acquire lifetime before a private caller or restart.
fn isolate_handoff() -> bool {
    isolation::run_exact(std::time::Duration::from_secs(60), |cmd| {
        for key in ["PATH", "TMPDIR", "SQUEAL_NODE", "SQUEAL_PEER_NODE"] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
    })
}
