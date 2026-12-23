//! What a publication shares with other worktrees, in short transactions.
//! A large repository has 80 MB of lists: one transaction held the main lock
//! for 20 s, and every hook of the clone missed its time (032-546).
use super::{File, Inventory, lists::Lists, walks};
use rusqlite::{Result, Transaction};
use squeal_store::repos::TestFileRef;
use std::time::{Duration, Instant};

/// A part ends at the first file after this time.
pub(crate) const PART: Duration = Duration::from_millis(100);

/// For a publication that is one transaction.
pub(super) fn far() -> Instant {
    Instant::now() + Duration::from_secs(3600)
}

impl Inventory {
    pub(super) fn sorted(&self) -> Vec<(&TestFileRef, &File)> {
        // Publish in primary-key order, including for the shared walk tables.
        let mut files: Vec<_> = self.files.iter().collect();
        files.sort_unstable_by_key(|(f, _)| (&f.project, &f.path));
        files
    }

    /// Store lists and walks from file `from` on, ahead of `replace_tracked`.
    /// It returns the file to go on from. No key names these rows yet. Nobody
    /// is the producer of the lists, so no reader trusts them, and a peer can
    /// still prune the walks. `replace_tracked` checks each row again.
    pub(crate) fn prepare(
        &self,
        tx: &Transaction<'_>,
        from: usize,
        end: Instant,
    ) -> Result<Option<usize>> {
        if self.tentative {
            return Ok(None);
        }
        // The same length: a page that only holds paths stays as it is later.
        let nobody = "-".repeat(self.worktree.len());
        let mut lists = Lists::new(tx, self.at, &nobody, false)?;
        let mut walks = walks::Writer::new(tx)?;
        for (i, (file, row)) in self.sorted().into_iter().enumerate().skip(from) {
            if i > from && Instant::now() >= end {
                return Ok(Some(i));
            }
            lists.publish(file, row)?;
            if let (Some(key), Some(walk)) = (&row.key, &row.walk) {
                walks.store(self, file, key, walk)?;
            }
        }
        Ok(None)
    }
}
