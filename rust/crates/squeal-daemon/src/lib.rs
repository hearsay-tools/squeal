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
// The random hunt of the reviews: tests/hunt/README.md.
#[cfg(all(test, feature = "dev-harness"))]
#[path = "../tests/hunt/mod.rs"]
mod hunt;
#[cfg(all(test, feature = "dev-harness"))]
#[allow(dead_code, clippy::duplicate_mod)] // The hunt drives journals only.
#[path = "../tests/common/engine/mod.rs"]
mod hunt_engine;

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

/// Probe only.
pub(crate) fn trace1230(text: std::fmt::Arguments<'_>) {
    use std::io::Write;
    static TO: std::sync::LazyLock<Option<std::sync::Mutex<std::fs::File>>> =
        std::sync::LazyLock::new(|| {
            let home = std::env::var_os("HOME").or_else(|| std::env::var_os("SQUEAL_NATIVE_HOME"));
            let path = home.map_or_else(std::env::temp_dir, std::path::PathBuf::from);
            let mut to = std::fs::OpenOptions::new();
            let to = to
                .create(true)
                .append(true)
                .open(path.join("trace1230.txt"));
            Some(to.ok()?.into())
        });
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    if let (Some(to), Ok(at)) = (&*TO, at) {
        let _ = writeln!(to.lock().unwrap(), "{:.3} {text}", at.as_secs_f64());
    }
}
