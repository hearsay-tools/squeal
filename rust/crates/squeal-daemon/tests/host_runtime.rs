//! The execution host as built for production but not enabled (row
//! 032-400): `Runtime::start` over the real process identity, wall clock and
//! CPU source, its paired `Capacity` driven by owner turns on the runtime's
//! own clock, its agent on its own thread. Permit files live in private
//! temporary runtime directories; other holders are other processes (this
//! binary again, or TypeScript 0.1.812's pool with `SQUEAL_NODE`).
#![cfg(unix)]

#[path = "host_pool/common.rs"]
#[allow(dead_code)]
mod common;
#[path = "host_agent/rig.rs"]
#[allow(dead_code)]
mod rig;
#[path = "host_runtime/started.rs"]
mod started;

#[path = "host_runtime/processes.rs"]
mod processes;
#[path = "host_runtime/restart.rs"]
mod restart;
#[path = "host_runtime/source.rs"]
mod source;

/// Run in a child process by `common::Child`: holds or probes permits.
#[test]
#[ignore = "a helper process, started by the tests that need another holder"]
fn host_pool_child() {
    common::child_main();
}
