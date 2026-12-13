//! The private Slow observer's one-hour clock (032-183, 190). Not a credential.
//! Capture before input. Bind all Evidence fields to the issue (192), alongside
//! the exact normalized hook, and freeze_ns to the progress transcript (193).
//! Resume only after authentication, with a matching live child on this host.
//! Never use receipt wall time, a caller's progress or a persisted clock alone.
//!
//! As in Step, elapsed time means Instant time (includes thread sleeps, not
//! machine suspend). No defense against a compromised kernel, same-user code,
//! mount substitution or snapshots of the machine. Sample outside SQL/locks.

use std::io::{Error, ErrorKind, Result};
use std::time::{Duration, Instant, SystemTime};

mod platform;
#[cfg(test)]
mod tests;

const LIMIT_MS: u64 = 3_600_000;

/// Linux nsfs device and inode of the sampling thread's time namespace.
/// Darwin has no time namespaces: both numbers must be zero there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Domain {
    pub boot: [u8; 16],
    pub dev: u64,
    pub ino: u64,
}

pub(crate) struct Entry {
    domain: Domain,
    origin_ns: u64,
    epoch_ms: u64,
}

/// Immutable issue material. Preserve ticks as exact integers, not JS numbers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Evidence {
    pub domain: Domain,
    pub origin_ns: u64,
    pub epoch_ms: u64,
    pub started_ms: u64,
}

/// Pair epoch_ms with anchor (the original entry, NOT the hook start).
/// Intersect deadline with any tighter host, transport or operation limit.
pub(crate) struct Local {
    pub evidence: Evidence,
    pub anchor: Instant,
    pub deadline: Instant,
    observed_ns: u64,
}

fn invalid() -> Error {
    Error::new(ErrorKind::InvalidData, "invalid observer clock evidence")
}

fn expired() -> Error {
    Error::new(ErrorKind::TimedOut, "observer deadline reached")
}

// A preemption between clock reads must not turn into unbounded skew.
fn narrow(before: Instant, after: Instant) -> Result<()> {
    if after
        .checked_duration_since(before)
        .is_none_or(|d| d >= Duration::from_millis(1))
    {
        return Err(invalid());
    }
    Ok(())
}

impl Entry {
    pub(crate) fn capture() -> Result<Self> {
        let before = Instant::now();
        let origin_ns = platform::tick_ns()?;
        let wall = SystemTime::now();
        narrow(before, Instant::now())?;
        let epoch_ms = wall
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|_| invalid())?
            .as_millis()
            .try_into()
            .map_err(|_| invalid())?;
        Ok(Self {
            domain: platform::domain()?,
            origin_ns,
            epoch_ms,
        })
    }

    /// Use the normalized Prepare start only to debit pre-entry setup. Input
    /// reading and all later work are already included by the shared ticks.
    pub(crate) fn start(self, started_ms: i64) -> Result<Local> {
        if !(0..=squeal_json::MAX_SAFE_INTEGER).contains(&started_ms) {
            return Err(invalid());
        }
        Evidence {
            domain: self.domain,
            origin_ns: self.origin_ns,
            epoch_ms: self.epoch_ms,
            started_ms: self.epoch_ms.min(started_ms as u64),
        }
        .resume(self.origin_ns)
    }
}

struct Sample {
    domain: Domain,
    before: Instant,
    tick_ns: u64,
    after: Instant,
}

impl Sample {
    fn read() -> Result<Self> {
        let domain = platform::domain()?;
        let before = Instant::now();
        let tick_ns = platform::tick_ns()?;
        let after = Instant::now();
        Ok(Self {
            domain,
            before,
            tick_ns,
            after,
        })
    }
}

impl Evidence {
    pub(crate) fn expiry_ns(self) -> Result<u64> {
        if self.origin_ns == 0
            || self.epoch_ms == 0
            || self.started_ms > self.epoch_ms
            || self.started_ms > squeal_json::MAX_SAFE_INTEGER as u64 - LIMIT_MS
        {
            return Err(invalid());
        }
        let end_ms = self.started_ms + LIMIT_MS;
        let left_ms = end_ms
            .checked_sub(self.epoch_ms)
            .filter(|&ms| ms > 0)
            .ok_or_else(expired)?;
        self.origin_ns
            .checked_add(left_ms * 1_000_000)
            .ok_or_else(invalid)
    }

    pub(crate) fn resume(self, freeze_ns: u64) -> Result<Local> {
        self.at(Sample::read()?, freeze_ns)
    }

    fn at(self, sample: Sample, freeze_ns: u64) -> Result<Local> {
        if self.domain != sample.domain || !(self.origin_ns..=sample.tick_ns).contains(&freeze_ns) {
            return Err(invalid());
        }
        narrow(sample.before, sample.after)?;
        let left = self
            .expiry_ns()?
            .checked_sub(sample.tick_ns)
            .ok_or_else(expired)?;
        // Instant is opaque. Back-project from the EARLY edge of the local
        // bracket, so the sampling gap cannot buy another fraction of a ms.
        // Never round elapsed to ms or add elapsed to epoch as well.
        let anchor = sample
            .before
            .checked_sub(Duration::from_nanos(sample.tick_ns - self.origin_ns))
            .ok_or_else(invalid)?;
        let deadline = sample
            .before
            .checked_add(Duration::from_nanos(left))
            .ok_or_else(invalid)?;
        if sample.after >= deadline {
            return Err(expired());
        }
        Ok(Local {
            evidence: self,
            anchor,
            deadline,
            observed_ns: sample.tick_ns,
        })
    }
}

impl Local {
    /// Call after freezing unfinished progress. A tick earlier than this at
    /// admission is reversal, even if it is later than the original entry.
    pub(crate) fn freeze_ns(self) -> Result<u64> {
        let sample = Sample::read()?;
        if sample.after >= self.deadline {
            return Err(expired());
        }
        Ok(self.evidence.at(sample, self.observed_ns)?.observed_ns)
    }
}
