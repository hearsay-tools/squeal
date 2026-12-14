//! Keep the original root-relative id beside its exact argv spelling (018-111).
use crate::process::split::split_batches;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct BatchFile {
    pub path: String,
    pub arg: String,
    /// Captured before launch. The test can retarget its own path.
    pub real: String,
}

impl BatchFile {
    pub(super) fn new(root: &Path, cwd: &Path, path: &str) -> Self {
        Self {
            path: path.into(),
            arg: pytest_path(root, cwd, path),
            real: super::text(&super::real(&root.join(path))),
        }
    }
}

pub(super) fn relative(base: &Path, path: &Path) -> String {
    let common = base
        .components()
        .zip(path.components())
        .take_while(|(a, b)| a == b)
        .count();
    let mut result: PathBuf = base.components().skip(common).map(|_| "..").collect();
    result.extend(path.components().skip(common));
    result.to_string_lossy().into_owned()
}

/// Inputs are absolute root and project cwd, and a normalized worktree-relative id.
pub fn pytest_path(root: &Path, cwd: &Path, path: &str) -> String {
    relative(cwd, &root.join(path))
}

pub fn split(
    root: &Path,
    cwd: &Path,
    files: &[String],
    size: usize,
    alone: impl Fn(&str) -> bool,
) -> Vec<Vec<BatchFile>> {
    let files = files.iter().map(|path| BatchFile::new(root, cwd, path));
    split_batches(
        files,
        size,
        |file| alone(&file.path),
        |file| file.arg.clone(),
    )
}
