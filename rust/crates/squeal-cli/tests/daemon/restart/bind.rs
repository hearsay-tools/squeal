//! 032-366, red until repaired (parent, 2026-12-21, from 368's report; not
//! for integration while red): the Pi and OpenCode JS host's
//! `squeal hook bind <harness>` under a confirmed `stop --until-start`. 011 C9:
//! the mark's scope is every session and harness in the worktree; no edit
//! starts a daemon and only `squeal start` clears the mark. At c6b3c14175 the
//! bind returns a registration, the root registers, and an edit runs.
//! Evidence: `research/beta-5-r6-stop-launch.md`.
use super::{
    FAILING, ORIGINAL, Repo, register, registered, repo, runs, saved, serving, status, stop, text,
};
use squeal_json::{Value, parse};
use std::{
    fs, thread,
    time::{Duration, Instant},
};

/// The JS host's bind, as the Pi and OpenCode adapters call it.
fn bind(repo: &Repo, harness: &str) -> Value {
    phased(repo, harness, &[])
}

/// 032-384: the installed resolvers' phased bind.
fn phased(repo: &Repo, harness: &str, phase: &[&str]) -> Value {
    let out = repo
        .cli()
        .args(["hook", "bind", harness])
        .args(phase)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    parse(text(&out).trim()).unwrap_or_else(|_| panic!("{out:?}"))
}

/// History pins: no engine, this server's exact epoch.
fn history(pins: &Value) -> bool {
    pins["registration"].is_null()
        && pins["history"]
            .as_str()
            .is_some_and(|h| h.len() == 33 && h.starts_with('h'))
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

/// 032-384, keeping 366's discrimination: an ordinary stop with an unchanged
/// tree binds History only; after a real edit on disk the same bind lifts
/// the stop, registers and the edit runs.
#[test]
fn an_ordinary_stop_binds_history_until_an_edit() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    stop(&repo, &[]);
    for harness in ["pi", "opencode"] {
        let pins = phased(&repo, harness, &["--phase", "prepare"]);
        assert!(history(&pins), "{harness}: {pins:?}");
        assert!(!registered(&repo), "{harness}: {pins:?}");
    }
    assert_eq!(status(&repo)["daemon"]["stopped"].as_bool(), Some(true));
    fs::write(repo.root.join("x.test.mjs"), FAILING).unwrap();
    let pins = phased(&repo, "pi", &["--phase", "prepare"]);
    assert!(pins["registration"].as_str().is_some(), "{pins:?}");
    assert!(pins["history"].is_null(), "{pins:?}");
    assert!(registered(&repo));
    let by = Instant::now() + Duration::from_secs(20);
    while runs(&repo, "x.test.mjs").is_empty() && Instant::now() < by {
        thread::sleep(Duration::from_millis(100));
    }
    assert!(!runs(&repo, "x.test.mjs").is_empty(), "the edit never ran");
}

/// Negative control: no stop, a cold bind starts the clone and registers.
/// Cleanup alone never registers.
#[test]
fn an_unstopped_bind_registers_but_the_end_phase_does_not() {
    let repo = repo(None, ORIGINAL);
    let pins = phased(&repo, "pi", &["--phase", "end"]);
    assert!(history(&pins), "{pins:?}");
    assert!(serving(&repo) && !registered(&repo), "{pins:?}");
    let pins = bind(&repo, "opencode");
    assert!(pins["registration"].as_str().is_some(), "{pins:?}");
    assert!(registered(&repo));
    // An engine is the binding for every phase, cleanup included.
    let end = phased(&repo, "pi", &["--phase", "end"]);
    assert_eq!(end["registration"], pins["registration"], "{end:?}");
}

/// A directory outside any opted-in worktree: `null`, exit 0, for both the
/// legacy and the phased call; an unknown phase is a usage error.
#[test]
fn a_bind_outside_an_opted_in_worktree_is_null() {
    let repo = repo(None, ORIGINAL);
    let outside = tempfile::tempdir().unwrap();
    let dir = outside.path().to_str().unwrap();
    for args in [vec![dir], vec!["--phase", "open", dir]] {
        let out = repo
            .cli()
            .args(["hook", "bind", "pi"])
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert_eq!(text(&out).trim(), "null", "{out:?}");
    }
    let out = repo
        .cli()
        .args(["hook", "bind", "pi", "--phase", "later"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert!(!serving(&repo));
}

/// 032-384 r1: a filesystem error is no opt-out. Inside the opted-in repo, a
/// cwd that cannot be resolved (an unsearchable parent) or whose own `.git`
/// cannot be probed (an unsearchable cwd) leaves the phased call without an
/// answer: exit 1, no output. The legacy call keeps its `null`.
#[test]
fn a_filesystem_error_is_unavailable_never_an_opt_out() {
    use std::os::unix::fs::PermissionsExt;
    let repo = repo(None, ORIGINAL);
    let blocked = repo.root.join("blocked");
    let inner = blocked.join("inner");
    let locked = repo.root.join("locked");
    fs::create_dir_all(&inner).unwrap();
    fs::create_dir(&locked).unwrap();
    let mode = |p: &std::path::Path, m| fs::set_permissions(p, fs::Permissions::from_mode(m));
    mode(&blocked, 0o000).unwrap();
    mode(&locked, 0o600).unwrap();
    let bites = fs::read_dir(&blocked).is_err() && locked.join(".git").try_exists().is_err();
    let call = |args: &[&str]| {
        repo.cli()
            .args(["hook", "bind", "opencode"])
            .args(args)
            .output()
            .unwrap()
    };
    let results = bites.then(|| {
        let inner = inner.to_str().unwrap();
        let locked = locked.to_str().unwrap();
        (
            call(&["--phase", "open", inner]),
            call(&["--phase", "prepare", locked]),
            call(&["--phase", "end", inner]),
            call(&[inner]),
        )
    });
    mode(&blocked, 0o700).unwrap();
    mode(&locked, 0o700).unwrap();
    let Some((open, prepare, end, legacy)) = results else {
        eprintln!("skipped: permissions do not bite (root?)");
        return;
    };
    for out in [open, prepare, end] {
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{out:?}");
    }
    assert_eq!(legacy.status.code(), Some(0), "{legacy:?}");
    assert_eq!(text(&legacy).trim(), "null", "{legacy:?}");
    assert!(!serving(&repo));
}
