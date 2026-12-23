//! 032-373 (decision 18549; 011 C9, 032 D15): after an edit under a held
//! stop, plain `squeal status` names no hook as the remedy: only `squeal
//! start` lifts the hold. Stable 0.1.812 names the next hook here; the
//! correction is the approved D15 difference. A live sibling root keeps the
//! clone daemon up and no hook runs in this worktree after the stop.
//! Extracted from 032-366's red `restart/launch.rs` (`58c2270ad9`); evidence:
//! `research/beta-5-r6-stop-launch.md`.
//!
//! Each step is followed by a direct Ping and Stats on the clone's socket, so
//! no `squeal status` call can be mistaken for the launcher.
use super::{FAILING, ORIGINAL, Repo, register, repo, saved, text, worktree};
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_json::{object, to_string};
use std::{
    fs,
    io::Write,
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};

/// Direct Ping and Stats: `None` when no daemon answers for this clone,
/// else the worktree ids of the roots it serves.
fn probe(repo: &Repo) -> Option<Vec<String>> {
    let layout = Scratch::open_live_in(&repo.root, Some(repo.runtime.clone())).ok()?;
    let by = Instant::now() + Duration::from_secs(1);
    let owner = socket::ping(&layout, by).ok()?;
    let stats = socket::call(&layout, &owner, &Request::Stats, by)
        .ok()?
        .ok()?;
    Some(
        stats["roots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["worktree"].as_str().unwrap_or_default().to_owned())
            .collect(),
    )
}

/// A Claude Code SessionStart in another worktree of the same clone.
fn start_in(repo: &Repo, dir: &Path) -> String {
    let payload = object! {
        "cwd" => ".",
        "session_id" => "s373-sibling",
        "hook_event_name" => "SessionStart",
        "source" => "startup"
    };
    let mut child = repo
        .cli()
        .current_dir(dir)
        .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
        .args(["hook", "claude-code", "session-start"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(to_string(&payload).as_bytes()).unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    text(&output)
}

/// Red before 032-373 and on 0.1.812: the notice led with "the next hook or
/// `squeal start` brings them up to date", a remedy the hold forbids.
#[test]
fn a_held_stop_status_names_no_hook_remedy_beside_a_live_sibling() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    let sibling = repo.runtime.join("sibling");
    let ok = repo
        .command("git")
        .args(["worktree", "add", "--detach", "-q"])
        .arg(&sibling)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    repo.roots.borrow_mut().push(sibling.clone());
    let started = start_in(&repo, &sibling);
    assert!(
        started.contains("SQUEAL · registered at revision"),
        "{started}"
    );
    let other = squeal_store::layout::worktree_id_of_real_path(
        sibling.canonicalize().unwrap().to_str().unwrap(),
    );
    // `stop()` expects no daemon at all; the sibling keeps the clone's up.
    let out = repo.cli().args(["stop", "--until-start"]).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let mut seen = vec![format!("after stop: {:?}", probe(&repo))];
    fs::write(repo.root.join("x.test.mjs"), FAILING).unwrap();
    seen.push(format!("after write: {:?}", probe(&repo)));
    let out = repo.cli().arg("status").output().unwrap();
    let status = text(&out);
    seen.push(format!("after status: {:?}", probe(&repo)));
    eprintln!("373 held status: {seen:#?}\n{status}");
    // The sibling's daemon serves throughout; this worktree's root never joins.
    let mine = worktree(&repo);
    for s in &seen {
        assert!(s.contains(&other) && !s.contains(&mine), "{seen:#?}");
    }
    assert!(out.status.success(), "{out:?}");
    // The notice still leads and names the change, with the one remedy.
    let lead = status.lines().next().unwrap_or_default();
    assert!(
        lead.starts_with("No daemon is running for this worktree")
            && lead.contains("x.test.mjs")
            && lead.ends_with("; only `squeal start` brings them up to date."),
        "{status}"
    );
    assert!(
        status.contains("no edit or Git operation starts one"),
        "{status}"
    );
    assert!(!status.contains("the next hook"), "{status}");
}
