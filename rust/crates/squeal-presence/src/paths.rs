//! Paths as Node's `path.join` makes them: joined, then `.` and `..` resolved by text.

use std::path::{Path, PathBuf};

use squeal_store::layout::normalize;

/// `join(base, ...parts)`, normalized by text as Node does, symlinks untouched.
pub fn node_join(base: &Path, parts: &[&str]) -> PathBuf {
    let mut joined = base.to_path_buf();
    for part in parts {
        joined.push(part);
    }
    normalize(&joined)
}
