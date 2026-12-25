//! `editedOnDisk` (`src/cli/status-stale.ts`, row 011-444): whether a path
//! holds other bytes than the daemon last recorded.

use std::path::Path;

use squeal_keys::files::{ObjectFormat, blob_hash};
use squeal_store::{Snapshot, StoreError, Stored};

use super::{COLUMNS, cached, seen};

/// Whether the regular file at `path` holds other bytes than its `file_hashes` row. A path with
/// no row was never recorded, and one that is gone is for the selection to tell: neither counts.
/// A stat that moved over the same bytes (a touch) is no edit.
pub fn edited_on_disk(
    s: &Snapshot<'_>,
    id: &str,
    root: &Path,
    path: &str,
) -> Result<bool, StoreError> {
    let columns = [&COLUMNS[..], &["hash"]].concat();
    let rows = s.select(
        "file_hashes",
        &columns,
        "WHERE worktree_id = ?1 AND path = ?2",
        [id, path],
    )?;
    let Some(row) = rows.first() else {
        return Ok(false);
    };
    if seen(Some(&cached(row)), root, path) {
        return Ok(false);
    }
    let at = root.join(path);
    if !std::fs::symlink_metadata(&at).is_ok_and(|m| m.is_file()) {
        return Ok(false);
    }
    let was = row.get("hash").and_then(Stored::as_text);
    let was = was.unwrap_or_default();
    // The hash's length names the repository's object format (spec 001 D3).
    let format = if was.len() == 64 {
        ObjectFormat::Sha256
    } else {
        ObjectFormat::Sha1
    };
    Ok(std::fs::read(&at).is_ok_and(|bytes| blob_hash(&bytes, format) != was))
}
