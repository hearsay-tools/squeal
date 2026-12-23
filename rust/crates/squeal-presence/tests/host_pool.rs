//! The capacity pool's file layer (row 032-360): the private directory, permits taken and held
//! by real connections in this and other processes, demand marks in TypeScript's bytes, and the
//! lock-safety rules of `squeal_presence::host::pool`. Every test works in its own temporary
//! directory; nothing reads or writes the live pool.
//!
//! The `ts` tests run TypeScript's own code (`tests/host_pool/ts.mjs`) and are ignored unless
//! asked for: `SQUEAL_NODE=$(command -v node) cargo test -p squeal-presence --test host_pool --
//! --ignored ts::` from `rust/`, with Node 22.19 or later and the repository's `src/` tree.
#![cfg(unix)]

#[path = "host_pool/common.rs"]
mod common;
#[path = "host_pool/dir.rs"]
mod dir;
#[path = "host_pool/locks.rs"]
mod locks;
#[path = "host_pool/mark.rs"]
mod mark;
#[path = "host_pool/permit.rs"]
mod permit;
#[path = "host_pool/ts.rs"]
mod ts;

/// Run in a child process by `common::Child`: holds or probes one permit.
#[test]
#[ignore = "a helper process, started by the tests that need another holder"]
fn pool_child() {
    common::child_main();
}
