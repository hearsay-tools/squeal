//! Hosted registration (row 032-410): `registration::Owners::hosted` over the
//! real execution host (400 `Runtime`), each root's settings resolved once
//! on its owner thread and submitted before it plans. Permit files live in
//! private runtime directories; other holders are other processes (this
//! binary's `host_pool_child`).
#![cfg(unix)]
use squeal_daemon as daemon;
#[allow(dead_code)]
mod common;
#[path = "common/engine/mod.rs"]
#[allow(dead_code)]
mod engine;
#[path = "registration/hosted/mod.rs"]
mod hosted;
#[path = "host_pool/common.rs"]
#[allow(dead_code)]
mod hp;
#[path = "common/late.rs"]
mod late;
#[path = "common/poll.rs"]
#[allow(dead_code)]
mod poll;

/// Run in a child process by `hp::Child`: holds or probes permits.
#[test]
#[ignore = "a helper process, started by the tests that need another holder"]
fn host_pool_child() {
    hp::child_main();
}
