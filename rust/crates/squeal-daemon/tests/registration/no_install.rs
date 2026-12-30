//! 032-1172: the boundary is the worktree, not Node's search path.
use crate::engine::*;
use std::fs;

#[test]
#[ignore = "requires paired Node executables"]
fn waits_for_own_install_then_catches_up_without_an_edit() {
    let repo = Repo::live(
        "import test from 'node:test';import 'example';test('works',()=>{});",
        true,
    );
    let root = &repo.root;
    fs::write(
        root.join("package.json"),
        r#"{"dependencies":{"example":"2"}}"#,
    )
    .unwrap();
    let parent = root.parent().unwrap().join("node_modules");
    fs::create_dir_all(parent.join("example")).unwrap();
    fs::write(parent.join(".package-lock.json"), "{}").unwrap();
    fs::write(
        parent.join("example/index.js"),
        "throw Error('wrong install')",
    )
    .unwrap();
    let pool = owners(&repo);
    let handle = pool.start(settings(root)).unwrap();
    let first = handle.refresh(true, end()).unwrap();
    assert!(first.detail.unwrap().files.is_empty());
    assert_eq!(first.observation.hosts, 0);
    fs::write(parent.join("example/index.js"), "module.exports = 2;").unwrap();
    fs::remove_dir(root.join("node_modules")).unwrap();
    std::os::unix::fs::symlink(&parent, root.join("node_modules")).unwrap();
    wait(|| {
        handle
            .status(true, end())
            .unwrap()
            .detail
            .unwrap()
            .files
            .first()
            .is_some_and(|f| f.current)
    });
    assert_eq!(handle.last().unwrap().notifications, 0);
    assert!(!handle.retire(end()).unwrap().failed);
}
