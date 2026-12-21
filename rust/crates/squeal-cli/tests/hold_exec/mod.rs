use std::{
    os::unix::fs::{DirBuilderExt, symlink},
    process::Command,
};

fn binary(root: &std::path::Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_squeal"));
    cmd.current_dir(root)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("HOME", root)
        .env("TMPDIR", root)
        .env("XDG_RUNTIME_DIR", root);
    cmd
}

#[test]
fn no_store_runs_the_child_and_keeps_its_status() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["hold", "exec"] {
        let out = binary(dir.path())
            .args([name, "--max=90s", "sh", "-c", "echo test; exit 7"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(7), "{out:?}");
        assert_eq!(out.stdout, b"test\n");
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(err.contains("nothing is on hold"));
        assert_eq!(err.contains("with host permit"), name == "exec");
    }
}

#[test]
fn runtime_alias_shares_the_private_permit_pool() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = dir.path().join("runtime");
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let alias = dir.path().join("alias");
    symlink(&runtime, &alias).unwrap();
    for name in ["hold", "exec"] {
        let out = binary(dir.path())
            .env("XDG_RUNTIME_DIR", &alias)
            .args([name, "--", "sh", "-c", "echo test; exit 7"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(7), "{out:?}");
        assert_eq!(out.stdout, b"test\n");
        assert!(runtime.join("squeal/pool.exec-gate.lock").is_file());
        assert!(runtime.join("squeal/pool.0.lock").is_file());
    }
}

#[test]
fn permit_pool_and_lock_symlinks_refuse_launch() {
    for leaf in ["squeal", "squeal/pool.exec-gate.lock", "squeal/pool.0.lock"] {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        if leaf == "squeal" {
            fs::DirBuilder::new().mode(0o700).create(&target).unwrap();
        } else {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(dir.path().join("squeal"))
                .unwrap();
            fs::File::create(&target).unwrap();
        }
        symlink(&target, dir.path().join(leaf)).unwrap();
        for name in ["hold", "exec"] {
            let out = binary(dir.path())
                .args([name, "--", "touch", "ran"])
                .output()
                .unwrap();
            assert_eq!(out.status.code(), Some(125), "{leaf}: {out:?}");
            assert!(String::from_utf8_lossy(&out.stderr).contains("could not take a host permit"));
            assert!(!dir.path().join("ran").exists());
        }
    }
}

#[test]
fn usage_before_delimiter_and_argv_after_it() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["hold", "exec"] {
        for args in [
            vec![],
            vec!["--"],
            vec!["--max", "0s", "true"],
            vec!["--max=0.1m", "true"],
            vec!["--local", "true"],
            vec!["--pool", "lan", "true"],
            vec!["--remote", "true"],
        ] {
            let out = binary(dir.path()).arg(name).args(args).output().unwrap();
            assert_eq!(out.status.code(), Some(2), "{out:?}");
            assert!(String::from_utf8_lossy(&out.stderr).contains(&format!(
                "usage: squeal {name} [--max <duration>] -- <command> [args...]"
            )));
        }
        let out = binary(dir.path())
            .args([name, "--", "printf", "%s", "--help"])
            .output()
            .unwrap();
        assert_eq!(out.stdout, b"--help");
    }
}

mod admission;
mod capacity;
mod fixture;
mod protocol;
use fixture::{Repo, wait};
use std::{fs, process::Stdio};

fn term(pid: u32) {
    assert!(
        Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status()
            .unwrap()
            .success()
    );
}
#[test]
fn live_hold_waiter_signal_and_last_release() {
    let mut repo = Repo::new();
    repo.start();
    let owner = repo
        .cli()
        .args(["hold", "--max", "30s", "--", "sleep", "20"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait(|| {
        repo.marks().len() == 1
            && repo
                .observation()
                .is_some_and(|o| o["held"].as_bool() == Some(true))
    });
    let row = &repo.entries()[0];
    assert_eq!(row["placement"], "local");
    assert_eq!(
        row["until"].as_i64().unwrap() - row["since"].as_i64().unwrap(),
        30000
    );
    if cfg!(target_os = "linux") {
        wait(|| repo.entries()[0]["child"]["pid"].as_i64().is_some());
        assert_eq!(row["wrapper"]["pid"].as_i64(), Some(owner.id().into()));
    }
    let waiter = repo
        .cli()
        .args(["exec", "--", "touch", "should-not-run"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait(|| repo.marks().len() == 2);
    assert_eq!(repo.entries().len(), 2);
    term(waiter.id());
    let out = waiter.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(143), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("held by command `sleep 20`"),
        "{out:?}"
    );
    assert_eq!(repo.entries().len(), 1);
    assert!(repo.observation().unwrap()["held"].as_bool().unwrap());
    assert!(!repo.root.join("should-not-run").exists());
    term(owner.id());
    let out = owner.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(143), "{out:?}");
    assert!(repo.entries().is_empty() && repo.marks().is_empty());
    wait(|| {
        repo.observation()
            .is_some_and(|o| o["held"].as_bool() == Some(false))
    });
}

#[test]
fn expiry_resumes_the_daemon_without_killing_the_command() {
    let mut repo = Repo::new();
    repo.start();
    let mut child = repo
        .cli()
        .args(["exec", "--max=2s", "--", "sleep", "15"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait(|| {
        repo.observation()
            .is_some_and(|o| o["held"].as_bool() == Some(true))
    });
    wait(|| {
        repo.entries().is_empty()
            && repo
                .observation()
                .is_some_and(|o| o["held"].as_bool() == Some(false))
    });
    assert!(child.try_wait().unwrap().is_none());
    assert_eq!(repo.marks().len(), 1);
    term(child.id());
    assert_eq!(child.wait().unwrap().code(), Some(143));
    assert!(repo.marks().is_empty());
}

#[test]
fn live_remote_tree_argv_exit_and_sweep_after_ssh_failure() {
    let mut repo = Repo::new();
    repo.remote("not-run");
    repo.start();
    for (fail, code) in [(true, 255), (false, 7)] {
        let flag = repo.home.join("fail");
        if fail {
            fs::write(&flag, "").unwrap();
        } else {
            fs::remove_file(flag).unwrap();
        }
        let out = repo
            .cli()
            .args([
                "exec",
                "--max",
                "1m",
                "--",
                "sh",
                "-c",
                "pwd; touch generated; printf '%s' \"$1\"; exit 7",
                "script",
                "a b'$c",
            ])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains("on remote machine")
                && err.contains("(1 m)")
                && !err.contains("not swept"),
            "{err}"
        );
        if !fail {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let root = std::path::Path::new(stdout.lines().next().unwrap());
            assert!(root.starts_with(repo.home.join("there")));
            assert!(!root.join("generated").exists(), "exec-end did not sweep");
            assert!(
                String::from_utf8_lossy(&out.stdout).ends_with("/root\na b'$c"),
                "{out:?}"
            );
        }
        assert!(repo.entries().is_empty() && repo.marks().is_empty());
        assert!(!repo.home.join("squeal/pool.0.lock").exists());
    }
}

#[test]
fn a_stalled_signal_helper_cannot_keep_the_remote_command_or_hold_alive() {
    let mut repo = Repo::new();
    repo.remote("not-run");
    repo.start();
    fs::write(repo.home.join("stall"), "").unwrap();
    let cli = repo
        .cli()
        .args(["exec", "--", "sleep", "10"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait(|| repo.home.join("started").exists());
    let entry = &repo.entries()[0];
    assert_eq!(entry["placement"], "remote");
    assert_eq!(entry["remoteMachineId"], "fake");
    assert!(repo.marks().is_empty());
    term(cli.id());
    let out = cli.wait_with_output().unwrap();
    assert!(repo.home.join("forwarded").exists());
    assert_eq!(out.status.code(), Some(143), "{out:?}");
    assert!(
        !String::from_utf8_lossy(&out.stderr).contains("not swept"),
        "{out:?}"
    );
    assert!(repo.entries().is_empty());
    assert_eq!(repo.observation().unwrap()["held"].as_bool(), Some(false));
}
