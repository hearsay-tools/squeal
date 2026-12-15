#[path = "tree/host.rs"]
mod host_tests;
#[path = "tree/install.rs"]
mod install;
#[path = "tree/lifecycle.rs"]
mod lifecycle;
#[path = "tree/ownership.rs"]
mod ownership;
#[path = "tree/sync.rs"]
mod sync;

use host::{HostError, TreeHost};
use squeal_json::JsString;
use squeal_remote::tree::*;
use squeal_remote::{
    package_manager::ManagerTools,
    tree_wire::{TreeWrite, pack_files},
};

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

fn claimant(id: &str) -> owner::TreeOwner {
    owner::TreeOwner {
        worktree_id: id.into(),
        sole: false,
    }
}
fn host(root: &Path) -> TreeHost {
    TreeHost::new(env(root)).unwrap()
}
fn attach(h: &mut TreeHost, id: &str, files: &[(&str, &str)]) -> Vec<JsString> {
    let mut files: Vec<_> = files.iter().map(|(p, b)| file(p, b)).collect();
    let entries: Vec<_> = files.iter().map(|(f, _)| f.clone()).collect();
    let missing = h.tree(&entries, Some(&claimant(id))).unwrap().missing;
    files.retain(|(f, _)| missing.contains(&f.path));
    if !files.is_empty() {
        h.write(&pack_files(&files)).unwrap()
    }
    missing
}
fn tools(root: &Path) -> ManagerTools {
    let dir = root.parent().unwrap().join("bin");
    ManagerTools {
        node_dir: dir.join("node"),
        npm: dir.join("npm"),
        first: vec![],
    }
}

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Avoid ETXTBSY if another test forks while the script is open for writing.
    assert!(
        std::process::Command::new("/bin/sh")
            .env_clear()
            .args([
                "-c",
                r#"printf '%s' "$1" > "$2" && /bin/chmod 755 "$2""#,
                "sh"
            ])
            .arg(format!("#!/bin/sh\nset -e\n{body}\n"))
            .arg(path)
            .status()
            .unwrap()
            .success()
    );
}
