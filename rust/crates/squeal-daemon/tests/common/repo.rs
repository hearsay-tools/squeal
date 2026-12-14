use crate::common::git;
use std::{fs, os::unix::fs::DirBuilderExt};

pub fn repo() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("repo");
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    git(&root, &["init", "-q"]);
    fs::write(root.join("tracked"), "ok").unwrap();
    git(&root, &["add", "."]);
    git(
        &root,
        &[
            "-c",
            "user.email=t@example.org",
            "-c",
            "user.name=T",
            "commit",
            "-qm",
            "init",
        ],
    );
    tmp
}
