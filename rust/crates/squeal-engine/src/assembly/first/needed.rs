//! Whether an edit beside a published listing is worth a first part.
use super::*;

impl WorktreeEngine {
    /// The scan that begins has to walk a long listing, though one is
    /// published. An open run belongs to that one and is judged by it, but
    /// one that gave way does not hold up the edit (`give_up_cut_runs`).
    /// Its kept walks are not told of the edit yet: those that it reaches are
    /// walked again too, for a widely imported file most of them (032-1076).
    pub(super) fn walks_again(&self) -> bool {
        if !self.flights.iter().all(Flight::gave_way) || self.tentative_inventory() {
            return false;
        }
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

    /// Whether the last listing names a test for the edit, or a new file may
    /// be one. Without this, a new document costs a listing for nothing.
    pub(super) fn may_pick(&self, pick: &Pick) -> bool {
        let files: Vec<_> = self.inventory.files(&self.ledger).map(|(_, f)| f).collect();
        let added = |c: &InvalidatedPath| {
            c.kind == squeal_wire::runner::Change::Add
                && edit::is_source(&c.path)
                && pick.paths.contains(&c.path)
        };
        self.invalidations.iter().any(added) || !pick.of(&files).is_empty()
    }

    /// The runs that the edit cut would be judged by the whole listing, and the
    /// edit would wait for it. Most of what they finished is of old keys now, as
    /// the edit reaches most tests. So nothing of them is saved, and all their
    /// files wait in the queue again. False while one still runs: its end
    /// begins the listing anew, and the edit gets its place then.
    pub(super) fn give_up_cut_runs(&mut self, due: bool) -> bool {
        if self.flights.iter().any(Flight::active) {
            self.first.due = due;
            return false;
        }
        for f in &mut self.flights {
            f.given_up = true;
        }
        true
    }
}
