//! 032-1377. A status that names test files can wait for them only once they
//! are listed. The list is published and its first run starts in one step, so a
//! wait that then asks for its files comes after that run. So the engine knows
//! the names as soon as somebody asks, and every list puts them in front.
//!
//! This is an order. A file that is not queued, or whose group waits for a
//! moment of its own, is left as it is, and no run is asked for.
use super::*;

impl WorktreeEngine {
    /// Somebody waits for the results of these files, by their paths. That
    /// ends with `set_asked(false)`.
    pub fn raise(&mut self, names: &[String]) {
        for name in names {
            if !self.raised.contains(name) {
                self.raised.push(name.clone());
            }
        }
        if self.raise_named() {
            self.planner_wake = None;
        }
    }

    /// Whether one of them is queued. Each keeps the place that it has.
    ///
    /// A first part is one run of the edit's own tests, which needs no place in the
    /// pool. Raised it would ask for one, and until the pool answers nothing runs, so
    /// everything would be listed first. The whole list raises what is left.
    pub(super) fn raise_named(&mut self) -> bool {
        let Some(index) = self
            .inventory
            .index
            .as_ref()
            .filter(|_| !self.raised.is_empty() && !self.inventory.partial)
        else {
            return false;
        };
        let paths = self.raised.iter();
        let paths = paths.filter_map(|p| self.ledger.paths().lookup(p.as_bytes()));
        let paths: HashSet<_> = paths.collect();
        let named = index.rows().iter().map(|(name, _)| name);
        let named = named.filter(|name| paths.contains(&name.1));
        let mut ids: Vec<_> = named.filter_map(|n| self.inventory.listed(n)).collect();
        ids.retain(|&id| {
            matches!(self.scheduler.state(id), Some((_, Phase::Queued)))
                && !self.scheduler.awaits_moment(id)
        });
        if ids.is_empty() {
            return false;
        }
        self.scheduler.promote(self.now, &ids, u64::MAX);
        true
    }
}
