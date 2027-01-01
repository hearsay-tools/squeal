//! Whether an edit beside a published listing is worth a first part.
use super::*;

impl WorktreeEngine {
    /// An open run belongs to the published listing and is judged by it. One that
    /// gave way, or has ended well or by a cut, waits aside for the next whole listing
    /// and does not hold up the edit (`set_cut_runs_aside`, 032-1377). But for the
    /// first kind, somebody who waits for an answer comes before the edit (032-1384).
    pub(super) fn may_go_first(&self) -> bool {
        let mut others = self.flights.iter().filter(|f| !f.gave_way()).peekable();
        let named = |f: &Flight| f.files.iter().any(|file| self.raised.contains(&file.path));
        let asked = || self.scheduler.has_request() || !self.remote.owed.is_empty();
        (others.peek().is_none() || others.all(|f| f.can_wait() && !named(f)) && !asked())
            && !self.tentative_inventory()
            && (self.leaves_many(0) || self.walks_again())
    }

    /// The last listing names a test for the edit, or a new file may be one, and
    /// the rest takes long. Without a test, a new document costs a listing for
    /// nothing. An edit of nearly all tests needs no second one either.
    pub(super) fn is_worth(&self, pick: &Pick) -> bool {
        let files: Vec<_> = self.inventory.files(&self.ledger).map(|(_, f)| f).collect();
        let added = |c: &InvalidatedPath| {
            c.kind == squeal_wire::runner::Change::Add
                && edit::is_source(&c.path)
                && pick.paths.contains(&c.path)
        };
        let own = pick.of(&files).len();
        (own > 0 || self.invalidations.iter().any(added))
            && (self.leaves_many(own) || self.walks_again())
            && !self.outlasts_ended(&pick.of(&files))
    }

    /// The tests of the long parts, without so many that are the edit's own.
    fn leaves_many(&self, own: usize) -> bool {
        let sizes = self.inventory.sizes().into_values();
        let long: usize = sizes.filter(|n| *n > self.reg.whole_listing).sum();
        long.saturating_sub(own) > self.reg.long_listing
    }

    /// The scan that begins has to walk a long listing, though one is
    /// published. Its kept walks are not told of the edit yet, so those that it
    /// ends are counted here: for a widely imported file most of them (032-1076).
    fn walks_again(&self) -> bool {
        self.inventory.sizes().into_iter().any(|(part, listed)| {
            let cache = self.scan.cache.get(&part);
            let holds = cache.map_or(0, |c| c.holds(&self.invalidations));
            listed.saturating_sub(holds) > self.reg.whole_listing
        })
    }
}
