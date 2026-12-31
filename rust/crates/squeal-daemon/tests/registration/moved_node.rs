//! 032-1274: what a hook reads of a worktree at rest after the session's Node
//! moved. Its Vitest host is closed, so only the comparison can tell.
use super::*;
use std::{fs, os::unix::fs::symlink, path::Path};

#[test]
#[ignore = "requires SQUEAL_NODE, SQUEAL_PEER_NODE and pnpm install"]
fn a_hook_at_rest_confirms_no_result_of_the_node_from_before() {
    let test = "import {it} from 'vitest';it('works',()=>{if(!process.version.startsWith(process.env.WANTED))throw Error(process.version)});";
    let repo = moves::vitest(&[("a.test.mjs", test)]);
    let bin = repo.root.parent().unwrap().join("bin");
    fs::create_dir(&bin).unwrap();
    let link = bin.join("node");
    let point = |node: &str| {
        let _ = fs::remove_file(&link);
        symlink(std::env::var_os(node).unwrap(), &link).unwrap();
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
    assert!(h.published(end()).unwrap().fresh);
    assert!(h.last().unwrap().quiet);
    point("SQUEAL_PEER_NODE");
    let fresh = h.published(end()).map(|e| e.fresh);
    assert!(!matches!(fresh, Ok(true)), "{fresh:?}");
    wait(|| now().is_some_and(|(next, passed)| next != key && !passed));
    assert!(!h.retire(end()).unwrap().failed);
}

/// `v26.` for Node 26.
fn major(node: &Path) -> String {
    let out = std::process::Command::new(node).arg("-v").output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    text.split_inclusive('.').next().unwrap().into()
}
