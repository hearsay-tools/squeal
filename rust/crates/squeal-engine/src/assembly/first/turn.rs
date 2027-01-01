//! 032-1356. How long the rest waits for first parts. Each edit meanwhile gets
//! a first part of its own, so with edits closer together than their tests take
//! nothing else was ever listed: of 2,966 tests 4 had a key, for as long as the
//! edits went on.
use super::*;

/// The rest waits this long for the tests of first parts, counted from the
/// first edit that left tests out. From then on it waits only for the start of
/// the edit's own tests, and is listed beside their run.
const ENDS_MS: u64 = 5_000;
/// And for so long it waits for that start: a run that no edit cut can hold the
/// place of those tests, or each edit can take it from the one before.
const STARTS_MS: u64 = 10_000;

impl WorktreeEngine {
    /// The tests of the published first part have run, or cannot, or the rest
    /// has waited long enough for them.
    pub(in crate::assembly) fn first_is_over(&self) -> bool {
        if !self.inventory.partial {
            return false;
        }
        let held = self.first.since.filter(|_| self.first.open);
        let held = held.map_or(0, |since| self.now.saturating_sub(since));
        let started = self.sequence > self.first.runs;
        self.flights.iter().all(|f| f.aside) || held >= STARTS_MS || held >= ENDS_MS && started
    }
    /// When to ask that again, if nothing else happens.
    pub(in crate::assembly) fn first_ends_at(&self) -> u64 {
        let since = self.first.since.filter(|_| self.first.open);
        let ends = since
            .into_iter()
            .flat_map(|s| [ENDS_MS, STARTS_MS].map(|ms| s + ms));
        ends.filter(|&at| at > self.now).min().unwrap_or(u64::MAX)
    }
}
