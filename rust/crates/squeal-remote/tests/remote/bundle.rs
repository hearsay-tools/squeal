#[path = "bundle/transfer.rs"]
mod transfer;
#[path = "bundle/wire.rs"]
mod wire;

use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

fn env(root: &Path) -> WorktreeEnv {
    WorktreeEnv::new(
        root.into(),
        root.into(),
        root.into(),
        root.join("git"),
        None,
        [("PATH".into(), std::env::var_os("PATH").unwrap())].into(),
    )
    .unwrap()
}
fn script(root: &Path, name: &str, body: &str) -> PathBuf {
    let path = root.join(name);
    let tmp = tempfile::NamedTempFile::new_in(root)
        .unwrap()
        .into_temp_path();
    fs::write(&tmp, format!("#!/bin/sh\nset -e\n{body}\n")).unwrap();
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755)).unwrap();
    tmp.persist(&path).unwrap();
    path
}
#[path = "bundle/cache.rs"]
mod cache;
#[path = "bundle/coverage.rs"]
mod coverage;
#[path = "bundle/install.rs"]
mod install;
#[path = "bundle/pnpm.rs"]
mod pnpm;
#[path = "bundle/setup.rs"]
mod setup;
