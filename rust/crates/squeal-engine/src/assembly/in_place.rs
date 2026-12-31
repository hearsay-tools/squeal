//! What a pass that is not stored yet does to files that stay where they are.
use super::*;
use crate::revision::Trigger;

impl WorktreeEngine {
    /// The files that the pending pass found written, when that is all that
    /// happened: each was a file before and is one now. None for anything else,
    /// as a new, a deleted or a renamed file, a folder, another HEAD or a lost
    /// event. A save by a temporary file is a write. So is one that a look at
    /// all files finds before its event came.
    pub fn pending_writes(&self) -> Option<Vec<&str>> {
        let Some((_, Write::Revision(rev))) = self.pending() else {
            return None;
        };
        let head = self.ledger.head()?;
        let merging = rev.head().unmerged.as_ref().is_some_and(|m| !m.is_empty());
        let same = head.head == rev.head().head && !merging;
        let known = matches!(rev.trigger(), Trigger::Watch | Trigger::Interval);
        if !known || !same || !self.pass.as_ref()?.only_files() {
            return None;
        }
        let mut paths = vec![];
        for update in rev.updates() {
            let old = self.ledger.record(update.path)?;
            let new = update.record.as_ref()?;
            if old != new {
                let path = str::from_utf8(self.ledger.paths().resolve(update.path)?).ok()?;
                // The ledger has a link as the file that git makes of it.
                let there = self.config.effective.root().join(path).symlink_metadata();
                if !there.is_ok_and(|m| m.is_file()) {
                    return None;
                }
                paths.push(path);
            }
        }
        Some(paths)
    }
}
