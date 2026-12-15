//! Agent37 provider tests (row 032-299).
use squeal_remote::{
    provider::{RemoteMachineProvider, Sharing},
    providers::agent37::Agent37Provider,
};

#[test]
fn policy_is_the_registered_shared_provider() {
    let policy = Agent37Provider.traits();
    assert_eq!(policy.kind, "agent37");
    assert_eq!(policy.sharing, Sharing::Always);
    assert!(policy.replace_on_slow_disk);
}
mod lifecycle;
mod servers;
use squeal_json::{Object, parse};
use squeal_remote::provider::MachineRequest;
use squeal_worktree::WorktreeEnv;
use std::{fs, os::unix::fs::PermissionsExt, path::Path};
fn executable(file: &Path, body: &str) {
    fs::write(file, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
}
fn env(root: &Path, vars: &[(&str, &str)]) -> WorktreeEnv {
    let path = format!("{}:/usr/bin:/bin", root.display());
    let mut values = std::collections::BTreeMap::from([
        ("PATH".into(), path.into()),
        ("HOME".into(), root.as_os_str().to_owned()),
        ("TMPDIR".into(), root.as_os_str().to_owned()),
    ]);
    for (k, v) in vars {
        values.insert((*k).into(), (*v).into());
    }
    WorktreeEnv::new(
        root.into(),
        root.into(),
        root.into(),
        "/usr/bin/git".into(),
        None,
        values,
    )
    .unwrap()
}
fn request(env: &WorktreeEnv) -> MachineRequest<'_> {
    MachineRequest {
        repository_key: "repo",
        worktree_id: "wt",
        common_dir: env.root(),
        remote_urls: &[],
        node_version: "v99.1.2",
        log: &|_| {},
        env,
        cancelled: None,
        claimed: None,
        pool: None,
        slot_index: None,
    }
}
fn config(url: &str) -> Object {
    let mut c = parse(r#"{"node":"remote-node","cache":"cache","bootstrap":"tree-sync"}"#)
        .unwrap()
        .as_object()
        .unwrap()
        .clone();
    c.insert("apiBaseUrl", url);
    c
}
mod api;
mod git;
mod node;
mod tunnel;
fn fake_ssh(root: &Path) {
    fs::create_dir(root.join("instance")).unwrap();
    executable(
        &root.join("ssh"),
        r#"echo call >> "$HOME/ssh.log"
[ ! -f "$HOME/offline" ] || exit 255
while [ $# -gt 0 ]; do case "$1" in -T) shift ;; -o|-i) shift 2 ;; *) break ;; esac; done
cd "$HOME/instance"
HOME="$HOME/instance" exec sh -c "$2""#,
    );
}
