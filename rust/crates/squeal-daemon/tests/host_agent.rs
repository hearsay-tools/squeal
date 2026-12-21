//! The host agent's synchronous rounds (row 032-378): one scheduler
//! `Exchange` driven into `HostPools` over real permit files and marks in
//! private temporary directories. Clocks move only when a test moves them;
//! other holders are other processes (this binary again). Nothing reads or
//! writes the live pool.
#![cfg(unix)]

#[path = "host_pool/common.rs"]
#[allow(dead_code)]
mod common;
#[path = "host_agent/rig.rs"]
mod rig;

#[path = "host_agent/cadence.rs"]
mod cadence;
#[path = "host_agent/contention.rs"]
mod contention;
#[path = "host_agent/failures.rs"]
mod failures;
#[path = "host_agent/lifetimes.rs"]
mod lifetimes;
#[path = "host_agent/purposes.rs"]
mod purposes;
#[path = "host_agent/registration.rs"]
mod registration;

/// Run in a child process by `common::Child`: holds or probes permits.
#[test]
#[ignore = "a helper process, started by the tests that need another holder"]
fn host_pool_child() {
    common::child_main();
}
