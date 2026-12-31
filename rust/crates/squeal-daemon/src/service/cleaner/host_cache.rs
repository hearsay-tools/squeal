//! The compile cache of the test hosts, to which Node only ever adds (032-1311).
//! The daemon is started without an environment, so only the hosts' own can say
//! where it is.
use super::{Cleaner, HOUR, Stopped};
use squeal_engine::assembly::compile_cache;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    time::{Duration, Instant},
};

pub(super) struct HostCache {
    /// Bytes in one folder.
    pub most: u64,
    pub every: Duration,
    pub last: Option<Instant>,
    /// The folders that hosts got since this was asked.
    pub given: fn() -> BTreeSet<PathBuf>,
}

impl Default for HostCache {
    fn default() -> Self {
        Self {
            most: compile_cache::MOST,
            every: HOUR,
            last: None,
            given: compile_cache::given,
        }
    }
}

/// Test fixture only (feature `dev-harness`, never the shipping CLI): a launched
/// daemon has no environment that could carry these.
#[cfg(feature = "dev-harness")]
impl HostCache {
    /// The milliseconds between two rounds and the most bytes, from a file
    /// beside the store.
    pub(super) fn of_test(&mut self, service: &super::Service) -> Option<Duration> {
        let store = service.scratch.database(super::Main).ok()?;
        let text = std::fs::read_to_string(store.with_file_name("host-cache-of-test")).ok()?;
        let (every, most) = text.trim().split_once(' ')?;
        self.every = Duration::from_millis(every.parse().ok()?);
        self.most = most.parse().ok()?;
        Some(self.every)
    }
}

impl Cleaner<'_> {
    /// A folder is shared by all clones, and a file that another daemon took
    /// away meanwhile is no fault. Without a new host since the last look there
    /// is nothing to look at.
    pub(super) fn trim_host_cache(&mut self) -> Result<(), Stopped> {
        let cache = &self.host_cache;
        if cache.last.is_some_and(|at| at.elapsed() < cache.every) {
            return Ok(());
        }
        let (folders, most) = ((cache.given)(), cache.most);
        if folders.is_empty() {
            return Ok(());
        }
        self.moment()?;
        self.host_cache.last = Some(Instant::now());
        for dir in folders {
            if let Err(e) = compile_cache::trim(&dir, most, || self.halted()) {
                eprintln!("cache of the test hosts: {}: {e}", dir.display());
            }
            self.going()?;
        }
        Ok(())
    }
}
