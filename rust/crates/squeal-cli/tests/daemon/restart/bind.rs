//! 032-366, red until repaired (parent, 2026-12-21, from 368's report; not
//! for integration while red): the Pi and OpenCode JS host's
//! `squeal hook bind <harness>` under a confirmed `stop --until-start`. 011 C9:
//! the mark's scope is every session and harness in the worktree; no edit
//! starts a daemon and only `squeal start` clears the mark. At c6b3c14175 the
//! bind returns a registration, the root registers, and an edit runs.
//! Evidence: `research/beta-5-r6-stop-launch.md`.
use super::{FAILING, ORIGINAL, Repo, register, registered, repo, runs, saved, status, stop, text};
use squeal_json::{Value, parse};
use std::{
    fs, thread,
    time::{Duration, Instant},
};

/// The JS host's bind, as the Pi and OpenCode adapters call it.
fn bind(repo: &Repo, harness: &str) -> Value {
    let out = repo.cli().args(["hook", "bind", harness]).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    parse(text(&out).trim()).unwrap_or_else(|_| panic!("{out:?}"))
}

fn held(repo: &Repo) -> bool {
    status(repo)["daemon"]["untilStart"].as_bool() == Some(true)
}

#[test]
fn a_held_stop_refuses_the_js_host_bind() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    stop(&repo, &["--until-start"]);
    // Per bind: (harness, registration returned, root registered, still held).
    let mut binds = vec![];
    for harness in ["pi", "opencode"] {
        let pins = bind(&repo, harness);
        binds.push((
            harness,
            !pins["registration"].is_null(),
            registered(&repo),
            held(&repo),
        ));
    }
    // An edit the hold must leave alone; nothing but the binds ran after the stop.
    fs::write(repo.root.join("x.test.mjs"), FAILING).unwrap();
    let by = Instant::now() + Duration::from_secs(10);
    while runs(&repo, "x.test.mjs").is_empty() && Instant::now() < by {
        thread::sleep(Duration::from_millis(100));
    }
    let ran = runs(&repo, ".test.mjs");
    eprintln!("366 bind: {binds:?}; runs 10 s after the edit: {ran:?}");
    for (harness, returned, root, still) in &binds {
        assert!(
            !returned && !root && *still,
            "{harness}: {binds:?}, {ran:?}"
        );
    }
    assert!(ran.is_empty(), "{binds:?}, {ran:?}");
}
