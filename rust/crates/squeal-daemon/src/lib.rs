//! Clone daemon: isolated development stores and the shipping live layout.

pub const VERSION: &str = env!("SQUEAL_VERSION");

mod bell;
mod panics;
mod primitives;
mod sql_budget;
mod took;
mod walks;

pub mod inventory;
pub mod journal;
pub mod launch;
pub mod ledger;
pub mod narrow;
pub mod registration;
pub mod scratch;
pub mod socket;
pub mod writer;

#[cfg(feature = "daemon-allocator")]
pub mod allocator;

pub mod results;

#[cfg(feature = "daemon-allocator")]
pub mod service;

pub mod commands;
pub mod consumers;
pub mod context;
pub mod hook_presence;
pub mod hook_read;
pub mod hook_registration;
pub mod host_pool;
pub mod invocation;
pub mod lifecycle;
pub mod receipts;
pub mod session_roots;
pub mod settlement;
pub mod stop_facts;
pub mod stop_text;
pub mod surfaces;
pub mod test_news;

pub mod delivery;
pub mod waiter_lock;

#[cfg(all(test, feature = "daemon-allocator"))]
mod test_isolation;

// Shared test rigs name this crate as the integration targets do.
#[cfg(test)]
extern crate self as squeal_daemon;
#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;
#[cfg(test)]
#[path = "../tests/common/late.rs"]
mod late;
#[cfg(test)]
#[path = "../tests/common/poll.rs"]
mod poll;
#[cfg(test)]
#[path = "../tests/results/prove.rs"]
mod prove;
#[cfg(test)]
#[path = "../tests/common/random.rs"]
mod random;

#[cfg(all(test, feature = "daemon-allocator"))]
#[path = "../tests/common/isolation.rs"]
mod isolation;
#[cfg(all(test, feature = "daemon-allocator"))]
#[path = "../tests/common/settings.rs"]
mod test_settings;
#[cfg(all(test, feature = "daemon-allocator"))]
use crate as daemon;

mod harness_process;
pub use harness_process::harness_process;

// Probe only: process counters, fixed step names and statement classes. No text or values.
pub(crate) fn mark(stage:&str, elapsed:u128) {
    use std::io::Write;
    if let Ok(mut f)=std::fs::OpenOptions::new().append(true).open("/var/tmp/cold-probe-1188") {
        let t=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let io=std::fs::read_to_string("/proc/self/io").unwrap();
        let field=|key:&str| io.lines().find_map(|s| s.strip_prefix(key)).unwrap().trim();
        let _=f.write_all(format!("{} {} {} {} {} {}\n",std::process::id(), t,field("read_bytes:"),field("rchar:"),elapsed,stage).as_bytes());
    }
}
