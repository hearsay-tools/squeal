//! 032-1024: a request that forces no run looks in the store first, as in the
//! TypeScript daemon (`Ledger.settle`). A listing looks there too, but another
//! worktree can have passed since the last one. What it finds is no result yet:
//! the files are listed once more, and that listing reads the store again and
//! takes what still stands, by the one way there is (`peer_results`).
use super::*;

impl WorktreeEngine {
    /// Whether a listing is on its way now that can take results for files
    /// without one. Without a hit nothing is listed and nothing changes.
    pub fn take_stored(&mut self) -> io::Result<bool> {
        let control = self.control();
        if control.quiet || self.tentative_inventory() {
            return Ok(false);
        }
        if !control.ready {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let Some(read) = &self.remote.lookup.results else {
            return Ok(false);
        };
        let mut files = Vec::new();
        for (id, name, key) in self.inventory.rows() {
            let known = self.outcomes.known_by_id(name);
            if key.key.is_empty() || known.is_some_and(|k| k.key.as_ref() == Some(&key.key)) {
                continue;
            }
            // Its own result comes soon.
            if let Some((_, Phase::Running(_))) = self.scheduler.state(id) {
                continue;
            }
            let file = self.inventory.file(&self.ledger, id);
            if !self.forced(&file) {
                files.push((file, key.key.clone()));
            }
        }
        if files.is_empty() {
            return Ok(false);
        }
        // Without an answer the tests run here.
        let Ok(hits) = read(&files) else {
            return Ok(false);
        };
        let usable = |(f, key): &(TestFileRef, String)| {
            (hits.get(f)).is_some_and(|k| self.whole(key, k) && self.counts_here(k))
        };
        files.retain(usable);
        if files.is_empty() {
            return Ok(false);
        }
        // A listing now would drop a run whose claim is still being written, and
        // that one would count as crashed. It is sent in a moment.
        if self.flights.iter().any(|f| f.unsent.is_some()) {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let files: Vec<_> = files.into_iter().map(|(f, _)| f).collect();
        self.look.extend(files.iter().cloned());
        self.restore_keys(&files, false)?;
        Ok(true)
    }
}
