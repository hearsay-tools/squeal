//! Clone daemon: isolated development stores and the shipping live layout.

pub const VERSION: &str = env!("SQUEAL_VERSION");

mod primitives;
mod sql_budget;

pub mod inventory;
pub mod journal;
pub mod launch;
pub mod ledger;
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

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;
#[cfg(test)]
#[path = "../tests/common/poll.rs"]
mod poll;

#[cfg(all(test, feature = "daemon-allocator"))]
#[path = "../tests/common/isolation.rs"]
mod isolation;
#[cfg(all(test, feature = "daemon-allocator"))]
#[path = "../tests/common/settings.rs"]
mod test_settings;
#[cfg(all(test, feature = "daemon-allocator"))]
use crate as daemon;

/// Harness identity (`src/harness/shared/harness-process.ts`). Without procfs
/// or a reliable ancestor leave expiry to the existing session timeout.
pub fn harness_process() -> Option<squeal_hooks::Process> {
    let ns = squeal_presence::host::pid_namespace()?;
    let mut pid = rustix::process::getppid()?.as_raw_pid() as u32;
    for _ in 0..4 {
        if pid <= 1 {
            return None;
        }
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let (_, tail) = stat.split_once('(')?;
        let (comm, rest) = tail.rsplit_once(')')?;
        let mut fields = rest.split_ascii_whitespace();
        if fields.next()? == "Z" || comm == "systemd" {
            return None;
        }
        let parent = fields.next()?.parse().ok()?;
        if !matches!(
            comm,
            "run"
                | "sh"
                | "dash"
                | "bash"
                | "zsh"
                | "ksh"
                | "mksh"
                | "fish"
                | "env"
                | "nohup"
                | "timeout"
        ) {
            return Some(squeal_hooks::Process::Identified {
                pid,
                start_time: fields.nth(17)?.parse().ok()?,
                pid_namespace: ns,
            });
        }
        pid = parent;
    }
    None
}
