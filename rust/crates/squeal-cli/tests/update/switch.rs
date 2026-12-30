//! The installer has the native home locked, but this repository was not
//! in its census. Starting it must not race the switch (032-1161).
use super::*;
use std::{io::Write, process::Stdio};

#[test]
fn a_switch_precedes_even_the_first_start_and_releases_on_exit() {
    let tmp = temp();
    let h = tmp.path();
    let repo = live::Repo::new(h, "new");
    let home = h.join("native");
    fs::create_dir(&home).unwrap();
    let guard = fs::File::open(&home).unwrap();
    guard.try_lock().unwrap();
    let hook = || {
        let mut child = repo
            .cmd(BIN)
            .args(["hook", "claude-code", "session-start"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let payload = squeal_json::to_string(&squeal_json::object! {
            "session_id" => "busy",
            "cwd" => h.join("new").to_str().unwrap(),
            "hook_event_name" => "SessionStart"
        });
        let _ = child.stdin.take().unwrap().write_all(payload.as_bytes());
        child.wait_with_output().unwrap()
    };
    let answer = hook();
    assert!(answer.status.success(), "{answer:?}");
    assert!(
        String::from_utf8_lossy(&answer.stdout).contains("switch"),
        "{answer:?}"
    );
    let start = repo.cmd(BIN).arg("start").output().unwrap();
    assert_eq!(start.status.code(), Some(3), "{start:?}");
    assert!(String::from_utf8_lossy(&start.stderr).contains("switch"));
    assert!(!h.join("new/.git/squeal/daemon-lifetime.lock").exists());
    for host in ["opencode", "pi"] {
        let bind = repo
            .cmd(BIN)
            .args(["hook", "bind", host, "--phase", "prepare"])
            .output()
            .unwrap();
        assert_eq!(bind.status.code(), Some(1), "{bind:?}");
        assert!(bind.stdout.is_empty() && bind.stderr.is_empty());
    }
    drop(guard);
    assert!(hook().status.success());
    ok(repo.cmd(BIN).arg("start"));
    ok(repo.cmd(BIN).arg("stop"));
}

#[test]
fn a_forward_update_never_installs_a_lower_release_or_beta() {
    let tmp = temp();
    let home = tmp.path();
    let update = |v: &str| {
        fixture::release(home, v);
        isolated(home, BIN)
            .args(["update", "--version", v, "--yes"])
            .output()
            .unwrap()
    };
    for (target, ok) in [
        ("0.2.0-beta.216", true),
        ("0.2.0-beta.99", false),
        ("0.2.0-beta.256", true),
        ("0.2.0", true),
        ("0.2.0-beta.256", false),
        ("0.2.10", true),
        ("0.2.9", false),
    ] {
        let out = update(target);
        assert_eq!(out.status.success(), ok, "{target}: {out:?}");
        if !ok {
            assert!(String::from_utf8_lossy(&out.stderr).contains("newer"));
        }
    }
    assert_eq!(
        home.join("native/current").read_link().unwrap(),
        Path::new("versions/0.2.10")
    );
}
