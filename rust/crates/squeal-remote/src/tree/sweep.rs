//! Sweep directory entries by their actual names. A link is a leaf, not
//! another directory to descend into. Never traverse the kept subtrees.
use crate::package_manager::remove;
use squeal_json::JsString;
use std::{collections::HashSet, fs, io, path::Path};

pub(super) fn state(root: &Path) -> io::Result<&Path> {
    root.parent()
        .filter(|p| p.is_absolute() && p.file_name().is_some())
        .ok_or_else(|| io::Error::other("expected an absolute tree root under a state directory"))
}
fn entries(dir: &Path) -> io::Result<Vec<fs::DirEntry>> {
    match dir.symlink_metadata() {
        Ok(m) if m.is_dir() => fs::read_dir(dir)?.collect(),
        Ok(_) => Err(io::Error::other(format!(
            "expected a directory at {}",
            dir.display()
        ))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e),
    }
}
pub(super) fn other_trees(state: &Path) -> io::Result<()> {
    let parent = state
        .parent()
        .filter(|p| p.ends_with("trees"))
        .ok_or_else(|| io::Error::other("expected a state directory under trees/"))?;
    for child in entries(parent)? {
        if child.path() != state {
            remove(&child.path())?
        }
    }
    Ok(())
}

pub(super) fn runs(state: &Path, mut live: impl FnMut(&str) -> bool) -> io::Result<()> {
    let dir = state.join("runs");
    for child in entries(&dir)? {
        if !child.file_name().to_str().is_some_and(&mut live) {
            remove(&child.path())?
        }
    }
    fs::create_dir_all(dir)
}

pub(super) fn leftovers(
    root: &Path,
    given: &HashSet<JsString>,
    switched: bool,
) -> io::Result<usize> {
    let files: HashSet<_> = given
        .iter()
        .filter_map(JsString::as_str)
        .map(Path::new)
        .collect();
    let parents = files.iter().flat_map(|p| p.ancestors().skip(1)).collect();
    let mut deleted = 0;
    walk(root, root, &files, &parents, &mut deleted)?;
    let tmp = state(root)?.join("tmp");
    for entry in entries(&tmp)? {
        if entry.file_name() == "coverage" {
            // Live siblings retain coverage on a same-owner exec sweep.
            if !switched {
                continue;
            }
            if entry.file_type()?.is_dir() {
                for child in entries(&entry.path())? {
                    remove(&child.path())?
                }
                continue;
            }
        }
        remove(&entry.path())?;
    }
    fs::create_dir_all(tmp)?;
    Ok(deleted)
}

fn walk(
    root: &Path,
    dir: &Path,
    files: &HashSet<&Path>,
    parents: &HashSet<&Path>,
    deleted: &mut usize,
) -> io::Result<bool> {
    let mut empty = true;
    for child in entries(dir)? {
        let at = child.path();
        let rel = at.strip_prefix(root).unwrap();
        let keep = if child.file_name() == "node_modules" || rel == Path::new(".git") {
            true
        } else if child.file_type()?.is_dir() {
            !walk(root, &at, files, parents, deleted)? || parents.contains(rel)
        } else {
            files.contains(rel)
        };
        if keep {
            empty = false;
        } else {
            remove(&at)?;
            *deleted += 1;
        }
    }
    Ok(empty)
}
