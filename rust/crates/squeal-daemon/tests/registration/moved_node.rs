//! 032-1274: what a hook reads of a worktree at rest after the session's Node
//! moved. Its Vitest host is closed, so only the comparison can tell.
use super::*;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
};

#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn a_hook_at_rest_confirms_no_result_of_the_node_from_before() {
    // `published` is what a hook asks, and `rest` a status (032-1264).
    moved(true, false, |h| h.published(end()).is_ok_and(|e| e.fresh));
}

#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn a_status_at_rest_confirms_no_result_of_the_node_from_before() {
    // Only Linux says which program a host runs.
    moved(cfg!(target_os = "linux"), false, |h| {
        h.rest(end()).is_ok_and(|s| s.observation.rest.is_some())
    });
}

/// As asdf, mise and volta do: `node` starts the Node that is selected, and
/// nothing on the disk that the comparison knows tells of another selection.
#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn a_status_at_rest_confirms_nothing_where_node_starts_another_program() {
    moved(false, true, |h| {
        h.rest(end()).is_ok_and(|s| s.observation.rest.is_some())
    });
}

/// `rests`: it confirms the result until the Node moves.
fn moved(rests: bool, starter: bool, confirms: impl Fn(&Handle) -> bool) {
    let test = "import {it} from 'vitest';it('works',()=>{if(!process.version.startsWith(process.env.WANTED))throw Error(process.version)});";
    let repo = moves::vitest(&[("a.test.mjs", test)]);
    let bin = repo.root.parent().unwrap().join("bin");
    fs::create_dir(&bin).unwrap();
    let link = bin.join("node");
    let mut selected = link.clone();
    if starter {
        selected = bin.join("selected");
        let text = format!("#!/bin/sh\nexec '{}' \"$@\"\n", selected.display());
        fs::write(&link, text).unwrap();
        fs::set_permissions(&link, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let point = |node: &str| {
        let _ = fs::remove_file(&selected);
        symlink(std::env::var_os(node).unwrap(), &selected).unwrap();
    };
    point("SQUEAL_NODE");
    let mut set = settings(&repo.root);
    set.node = link.clone();
    let path = squeal_worktree::path_first(&link, None).unwrap();
    set.env.insert("PATH".into(), path);
    set.env.insert("WANTED".into(), major(&link).into());
    let pool = owners(&repo);
    let h = pool.start(set).unwrap();
    // The one file's key and whether it passed, once that is current.
    let now = || {
        let detail = h.refresh(true, end()).ok()?.detail?;
        let file = detail.files.into_iter().next().filter(|f| f.current)?;
        let states = &file.known.as_ref()?.states;
        let passed = states
            .iter()
            .all(|s| s.outcome == squeal_engine::outcomes::Outcome::Pass);
        Some((file.key.clone(), passed))
    };
    wait(|| now().is_some());
    let (key, passed) = now().unwrap();
    assert!(passed);
    wait(|| h.last().is_ok_and(|o| o.quiet));
    assert_eq!(confirms(&h), rests);
    if !rests {
        // The refusal has asked for a listing, which confirms it.
        wait(|| now().is_some());
        wait(|| h.last().is_ok_and(|o| o.quiet));
    }
    assert!(h.last().unwrap().quiet);
    point("SQUEAL_PEER_NODE");
    assert!(!confirms(&h));
    wait(|| now().is_some_and(|(next, passed)| next != key && !passed));
    assert!(!h.retire(end()).unwrap().failed);
}

/// `v26.` for Node 26.
fn major(node: &Path) -> String {
    let out = std::process::Command::new(node).arg("-v").output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    text.split_inclusive('.').next().unwrap().into()
}
