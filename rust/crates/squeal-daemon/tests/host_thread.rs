//! One sleeping host agent thread per clone (row 032-389): the real
//! `Exchange`, driver and permit files in private temporary directories,
//! the agent built on its own thread. The thread parks on real condition
//! variables, so the clone clock is real elapsed time, read by the agent,
//! the owners and the thread alike; holders elsewhere are other processes
//! (this binary again).
#![cfg(unix)]

#[path = "host_pool/common.rs"]
#[allow(dead_code)]
mod common;
#[path = "host_agent/rig.rs"]
#[allow(dead_code)]
mod rig;
#[path = "host_thread/threaded.rs"]
mod threaded;

#[path = "host_thread/bounds.rs"]
mod bounds;
#[path = "host_thread/failure.rs"]
mod failure;
#[path = "host_thread/lifecycle.rs"]
mod lifecycle;

/// Run in a child process by `common::Child`: holds or probes permits.
#[test]
#[ignore = "a helper process, started by the tests that need another holder"]
fn host_pool_child() {
    common::child_main();
}
