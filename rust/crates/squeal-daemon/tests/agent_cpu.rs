//! CPU accounting on the host agent's synchronous rounds (row 032-388): the
//! clone's one split (032-375) driven by actual registrations, executing
//! weights and rounds of the 032-378 agent over the real 032-365 exchange,
//! real permit files and marks in private temporary directories. Clocks
//! move only when a test moves them; the CPU source is a fake meter on the
//! same monotonic clock, and `/proc` once on Linux. Nothing reads or writes
//! the live pool.
#![cfg(unix)]

#[path = "host_pool/common.rs"]
#[allow(dead_code)]
mod common;
#[path = "agent_cpu/meter.rs"]
mod meter;
#[path = "agent_cpu/rig.rs"]
mod rig;

#[path = "agent_cpu/gate.rs"]
mod gate;
#[path = "agent_cpu/lifetimes.rs"]
mod lifetimes;
#[path = "agent_cpu/registration.rs"]
mod registration;
#[path = "agent_cpu/retry.rs"]
mod retry;
#[path = "agent_cpu/sampling.rs"]
mod sampling;

/// Run in a child process by `common::Child`: holds or probes permits.
#[test]
#[ignore = "a helper process, started by the tests that need another holder"]
fn host_pool_child() {
    common::child_main();
}
