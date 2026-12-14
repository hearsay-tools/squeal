mod parse;
mod resolution;
use squeal_graph::js::Graph;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/fixtures/node-test")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn write(root: &Path, path: &str, content: &str) {
    let target = root.join(path);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(target, content).unwrap();
}

fn tree(files: &[(&str, &str)]) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    for (path, content) in files {
        write(root.path(), path, content);
    }
    root
}

const TSX: &[&str] = &["--import", "tsx"];
mod incremental;
mod packages;
mod preloads;
mod walk;
use squeal_graph::js::{Change, InvalidatedPath};
fn changed(path: &str, kind: Change) -> InvalidatedPath {
    InvalidatedPath {
        path: path.into(),
        kind,
    }
}
