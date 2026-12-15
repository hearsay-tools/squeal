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
#[path = "bundle/transfer.rs"]
mod transfer;
#[path = "bundle/wire.rs"]
mod wire;

use squeal_worktree::WorktreeEnv;
use std::{
    path::{Path, PathBuf},
    process::Command,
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
    // A concurrent test's fork can inherit our writable descriptor until exec,
    // causing ETXTBSY. Only a separate, single-threaded writer opens the script.
    let status = Command::new("/bin/sh")
        .current_dir(root)
        .env_clear()
        .args([
            "-c",
            r#"printf '%s' "$1" > "$2" && /bin/chmod 755 "$2""#,
            "sh",
        ])
        .arg(format!("#!/bin/sh\nset -e\n{body}\n"))
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    path
}
