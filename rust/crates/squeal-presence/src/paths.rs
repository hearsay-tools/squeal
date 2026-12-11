//! Paths as Node's `path.join` makes them: joined, then `.` and `..` resolved by text.

use std::path::{Component, Path, PathBuf};

/// `join(base, ...parts)`, normalized by text as Node does, symlinks untouched.
pub fn node_join(base: &Path, parts: &[&str]) -> PathBuf {
    let mut joined = base.to_path_buf();
    for part in parts {
        joined.push(part);
    }
    normalize(&joined)
}

/// `path` with `.` and `..` resolved by text.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}
