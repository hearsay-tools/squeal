//! Native Rust `pytest` runner host (032 Wave 8a, row 032-276).
pub mod batches;
pub mod enumerate;
pub mod environment;
pub mod run;
mod runtime;

use squeal_worktree::WorktreeEnv;
use std::collections::BTreeMap;
use std::io;
use std::path::{Component, Path, PathBuf};

/// One settled pytest project. Paths in include/exclude and python are relative to cwd.
#[derive(Default, Clone)]
pub struct Project {
    pub name: String,
    pub cwd: PathBuf,
    pub python: Option<String>,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    /// With no explicit include, use pytest's testpaths and python_files.
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub tox_parallel_env: bool,
    pub slot_max: Option<usize>,
}

impl Project {
    pub fn directory(&self, tree: &WorktreeEnv) -> io::Result<PathBuf> {
        let cwd = resolve(tree.root(), &self.cwd);
        if !cwd.starts_with(tree.root())
            || !cwd.canonicalize()?.starts_with(tree.root().canonicalize()?)
        {
            return Err(io::Error::other(format!(
                "pytest cwd outside worktree: {}",
                cwd.display()
            )));
        }
        Ok(cwd)
    }
}

/// Like path.resolve, without following a venv's bin/python symlink.
fn resolve(base: &Path, path: impl AsRef<Path>) -> PathBuf {
    let mut result = PathBuf::new();
    for component in base.join(path).components() {
        match component {
            Component::ParentDir => {
                result.pop();
            }
            Component::CurDir => {}
            other => result.push(other),
        }
    }
    result
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

/// Expand only the execution overlay. Portable environment hashes retain the
/// project's templates, independent of the slot a batch happens to acquire.
pub struct Slot {
    number: usize,
    pub worktree: String,
}
impl Slot {
    pub fn new(tree: &WorktreeEnv, number: usize) -> Self {
        let token = &squeal_keys::digest::sha256_text(&text(&real(tree.root())))[..8];
        Self {
            number,
            worktree: format!("{token}_{number}"),
        }
    }
    pub fn expand(&self, value: &str) -> String {
        value
            .replace("{slot}", &self.number.to_string())
            .replace("{slot0}", &self.number.saturating_sub(1).to_string())
            .replace("{worktreeSlot}", &self.worktree)
    }
}
