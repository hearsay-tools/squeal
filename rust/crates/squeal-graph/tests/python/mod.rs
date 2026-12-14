mod oracle;
mod parse;
mod roots;

use std::{
    fs,
    path::{Path, PathBuf},
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/fixtures/pytest")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn write(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
mod graph;
mod invalidate;
mod search;

fn small() -> (tempfile::TempDir, Vec<String>) {
    fn copy(src: &Path, rel: &Path, to: &Path, files: &mut Vec<String>) {
        for entry in fs::read_dir(src.join(rel)).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "__pycache__" {
                continue;
            }
            let path = rel.join(&name);
            if entry.file_type().unwrap().is_dir() {
                fs::create_dir(to.join(&path)).unwrap();
                copy(src, &path, to, files);
            } else if name.ends_with(".py") || name == "pyproject.toml" {
                fs::copy(entry.path(), to.join(&path)).unwrap();
                if name.starts_with("test_") {
                    files.push(path.to_str().unwrap().to_owned());
                }
            }
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    let mut files = vec![];
    copy(&fixture("small"), Path::new(""), tmp.path(), &mut files);
    files.sort();
    (tmp, files)
}
