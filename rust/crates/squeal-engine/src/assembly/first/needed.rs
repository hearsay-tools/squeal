//! Whether an edit beside a published listing is worth a first part.
use super::*;

impl WorktreeEngine {
    /// An open run belongs to the published listing and is judged by it, but one
    /// that gave way does not hold up the edit (`set_cut_runs_aside`).
    pub(super) fn may_go_first(&self) -> bool {
        self.flights.iter().all(Flight::gave_way)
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
    }

    /// The tests of the long parts, without so many that are the edit's own.
    fn leaves_many(&self, own: usize) -> bool {
        let sizes = self.inventory.sizes().into_values();
        let long: usize = sizes.filter(|n| *n > self.reg.whole_listing).sum();
        long.saturating_sub(own) > self.reg.long_listing
    }

    /// The scan that begins has to walk a long listing, though one is
    /// published. Its kept walks are not told of the edit yet: those that it
    /// reaches are walked again too, for a widely imported file most of them
    /// (032-1076).
    fn walks_again(&self) -> bool {
        let mut reached = HashMap::<_, usize>::new();
        for &id in self
            .affected
            .iter()
            .filter(|&&id| self.inventory.contains(id))
        {
            let part = self.inventory.part(id);
            let file = self.inventory.file(&self.ledger, id);
            let walk = self.scan.cache.get(&part).and_then(|c| c.walk(&file));
            *reached.entry(part).or_default() += usize::from(walk.is_some());
        }
        self.inventory.sizes().into_iter().any(|(part, listed)| {
            let kept = self.scan.cache.get(&part).map_or(0, scan::Part::walked);
            let holds = kept - reached.get(&part).unwrap_or(&0);
            listed.saturating_sub(holds) > self.reg.whole_listing
        })
    }
}
