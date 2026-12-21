//! The execution-host permit driver (row 032-363): `squeal_daemon::host_pool`
//! over real permit files and marks in private temporary directories, with
//! other holders in other processes (this binary again, or TypeScript's own
//! pool under Node). Nothing reads or writes the live pool.
//!
//! The `ts` tests are ignored unless asked for: from `rust/`,
//! `SQUEAL_NODE=$(command -v node) cargo test -p squeal-daemon --test
//! host_pool -- --ignored ts::`, Node 22.19 or later, repository `src/`.
#![cfg(unix)]

#[path = "host_pool/common.rs"]
mod common;
#[path = "host_pool/foreign.rs"]
mod foreign;
#[path = "host_pool/incarnations.rs"]
mod incarnations;
#[path = "host_pool/lease.rs"]
mod lease;
#[path = "host_pool/processes.rs"]
mod processes;
#[path = "host_pool/siblings.rs"]
mod siblings;
#[path = "host_pool/ts.rs"]
mod ts;
#[path = "host_pool/withdraw.rs"]
mod withdraw;

/// Run in a child process by `common::Child`: holds or probes permits.
#[test]
#[ignore = "a helper process, started by the tests that need another holder"]
fn host_pool_child() {
    common::child_main();
}
