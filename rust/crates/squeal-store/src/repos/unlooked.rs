//! 032-1051: the mark of a daemon that has not compared the disk yet.

use crate::{Snapshot, StoreError};

/// The meta key of the mark.
pub fn unlooked_meta_key(worktree_id: &str) -> String {
    format!("dev.ledger.{worktree_id}.unlooked")
}

/// Whether the worktree's last daemon began and has not saved a pass over the disk.
pub fn unlooked(s: &Snapshot<'_>, worktree_id: &str) -> Result<bool, StoreError> {
    Ok(s.meta(&unlooked_meta_key(worktree_id))?.is_some())
}
