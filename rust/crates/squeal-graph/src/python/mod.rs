//! Python static import graph via `tree-sitter-python` (row 032-282).
mod parse;
pub use parse::{ImportKind, ParsedPython, PythonImport, parse_python};
mod derive;
mod layout;
mod project;
mod setup;
pub use derive::{DerivedRoots, Finder, MappedModule, derive_roots};
mod search;
mod site;
mod stdlib;
pub use search::{ImportMode, Location, SearchPath, SearchSource, basedir, search_path};
pub use stdlib::stdlib_names;

use std::path::PathBuf;

/// Test files are worktree-relative. All configuration paths are absolute;
/// optional paths may also be given relative to the pytest cwd.
#[derive(Debug, Clone)]
pub struct PytestGraphOptions {
    pub root: PathBuf,
    pub cwd: PathBuf,
    pub rootdir: Option<PathBuf>,
    pub env: Option<PathBuf>,
    pub import_mode: ImportMode,
    pub pythonpath: Vec<PathBuf>,
    pub config_file: Option<PathBuf>,
    pub test_files: Vec<String>,
}
impl PytestGraphOptions {
    pub fn new(root: impl Into<PathBuf>, test_files: &[&str]) -> Self {
        let root = root.into();
        Self {
            cwd: root.clone(),
            root,
            rootdir: None,
            env: None,
            import_mode: ImportMode::Prepend,
            pythonpath: vec![],
            config_file: None,
            test_files: test_files.iter().map(|s| s.to_string()).collect(),
        }
    }
}
mod closures;
mod graph;
mod modules;
mod paths;
mod resolver;
pub use closures::{AffectedPaths, StaticClosure, TestFileClosure};
pub use graph::{ChangeKind, InvalidatedPath, PytestGraph};
