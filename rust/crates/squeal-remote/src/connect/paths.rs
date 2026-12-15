//! Tree identity is independent of the versioned bundle (026 D16, D22).
use crate::{
    bundle::bundle_dir,
    provider::{RemotePlaces, SshTarget},
    ssh::{RunOptions, shell_quote, ssh_failure, ssh_run},
};
use squeal_keys::digest::{sha256_hex, sha256_text};
use squeal_wire::HostRunner;
use squeal_worktree::WorktreeEnv;
use std::path::Path;

pub fn tree_dir(places: &RemotePlaces, root: &Path) -> String {
    places.tree.clone().unwrap_or_else(|| {
        let key = sha256_hex(&[
            rustix::system::uname().nodename().to_bytes(),
            b"\0",
            root.as_os_str().as_encoded_bytes(),
        ]);
        format!("{}/squeal/trees/{}", places.cache, &key[..16])
    })
}

pub fn repository_hash(key: &str) -> String {
    sha256_text(key)
}
pub fn repository_tree_dir(cache: &str, key: &str) -> String {
    format!("{cache}/squeal/trees/repo-{}", &repository_hash(key)[..16])
}
pub fn slot_tree_dir(cache: &str, key: &str, slot: usize) -> String {
    format!("{}-slot-{slot}", repository_tree_dir(cache, key))
}
pub fn is_slot_tree(tree: &str) -> bool {
    let Some((hash, index)) = tree
        .rsplit_once("/repo-")
        .and_then(|(_, part)| part.split_once("-slot-"))
    else {
        return false;
    };
    hash.len() == 16
        && hash.bytes().all(|c| matches!(c,b'0'..=b'9'|b'a'..=b'f'))
        && !index.is_empty()
        && index.bytes().all(|c| c.is_ascii_digit())
}
pub fn sole_tree(places: &RemotePlaces) -> bool {
    places.tree.as_ref().is_some_and(|s| !is_slot_tree(s))
}

pub fn host_command(
    places: &RemotePlaces,
    version: &str,
    cli: &str,
    tree: &str,
    runner: HostRunner,
    nice: u8,
) -> String {
    let node = shell_quote(&places.node);
    let cli = shell_quote(&format!("{}/{cli}", bundle_dir(places, version)));
    let root = shell_quote(&format!("{tree}/root"));
    let base = format!(
        "{node} --disable-warning=ExperimentalWarning {cli} runner-host {root} --runner {} --tree",
        runner.as_str()
    );
    if nice == 0 {
        return format!("exec {base}");
    }
    let base = format!("{base} --nice {nice}");
    format!(
        "if command -v nice >/dev/null 2>&1; then exec nice -n {nice} {base}; else exec {base}; fi"
    )
}

pub fn remote_tree_dir(
    env: &WorktreeEnv,
    target: &SshTarget,
    tree: &str,
    deadline_ms: u64,
) -> Result<String, String> {
    let q = shell_quote(tree);
    let made = ssh_run(
        env,
        target,
        &format!("mkdir -p {q}/tmp/coverage {q}/cache && cd {q} && pwd -P"),
        RunOptions::new(deadline_ms),
    );
    let what = format!(
        "could not make {tree}/tmp and {tree}/cache on {}",
        target.destination
    );
    if made.code != Some(0) {
        return Err(ssh_failure(&what, &made));
    }
    let dir = made.stdout.trim();
    if !dir.starts_with('/') {
        return Err(format!(
            "{what}: pwd printed {}",
            squeal_json::Value::from(dir)
        ));
    }
    Ok(dir.into())
}
