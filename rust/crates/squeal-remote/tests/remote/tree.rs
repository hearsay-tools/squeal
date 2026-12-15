use squeal_json::JsString;
use squeal_remote::tree::*;

#[test]
fn literal_pathspecs_are_bounded_by_count_and_encoded_bytes() {
    let mut names: Vec<JsString> = (0..100).map(|i| format!("a{i}").into()).collect();
    assert_eq!(tree_pathspecs(&names).unwrap()[0], ":(literal)a0");
    names.push("b".into());
    assert!(tree_pathspecs(&names).is_none());
    assert!(tree_pathspecs(&["日".repeat(5500).into()]).is_none());
}

use squeal_remote::tree_wire::{TreeEntry, TreeMode, tree_blob, unpack_files};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    time::{Duration, SystemTime},
};
use tempfile::tempdir;

fn env(root: &Path) -> WorktreeEnv {
    fs::create_dir_all(root).unwrap();
    let state = root.parent().unwrap();
    let temp = state.join("tmp");
    fs::create_dir_all(&temp).unwrap();
    WorktreeEnv::new(
        root.into(),
        temp,
        state.into(),
        "/usr/bin/git".into(),
        None,
        [
            (
                "PATH".into(),
                format!("{}:/usr/bin:/bin", state.join("bin").display()).into(),
            ),
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
        ]
        .into(),
    )
    .unwrap()
}
fn git(e: &WorktreeEnv, args: &[&str]) {
    let out = e
        .command(e.git())
        .unwrap()
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
fn commit(e: &WorktreeEnv) {
    git(e, &["init", "-q"]);
    git(e, &["add", "--all"]);
    git(e, &["commit", "-qm", "init"]);
}
fn put(root: &Path, path: &str, data: &str) {
    let at = root.join(path);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, data).unwrap();
}
fn old(at: &Path) {
    fs::File::open(at)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(60))
        .unwrap()
}
fn names(paths: &[&str]) -> Vec<JsString> {
    paths.iter().map(|&s| s.into()).collect()
}
fn file(path: &str, bytes: &str) -> (TreeEntry, Vec<u8>) {
    (
        TreeEntry {
            path: path.into(),
            blob: tree_blob(bytes.as_bytes()).into(),
            mode: TreeMode::Plain,
        },
        bytes.as_bytes().to_owned(),
    )
}

#[path = "tree/ownership.rs"]
mod ownership;
#[path = "tree/sync.rs"]
mod sync;
fn claimant(id: &str) -> owner::TreeOwner {
    owner::TreeOwner {
        worktree_id: id.into(),
        sole: false,
    }
}
