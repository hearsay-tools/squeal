use super::*;
use squeal_json::{array, object, to_string};
use std::os::unix::fs::PermissionsExt;

fn dormant() -> Repo {
    let r = Repo::new();
    let config = r.home.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let remote = object! {
        "target"=>"fake", "start"=>"on-demand", "runners"=>array!["node-test"],
        "lanes"=>"all", "planning"=>"local", "whenLost"=>"not-run",
        "diskCheck"=>object!{"enabled"=>false}
    };
    let settings = object! {"repositories"=>object!{r.root.to_str().unwrap()=>remote}};
    fs::write(config.join("pools.json"), to_string(&settings)).unwrap();
    let ssh = r.home.join("ssh");
    fs::write(
        &ssh,
        r#"#!/bin/sh
set -eu
for cmd; do :; done
printf '%s\n' "$cmd" >> "$HOME/ssh.log"
HOME="$HOME/there"
export HOME
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
"#,
    )
    .unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o700)).unwrap();
    let path = squeal_worktree::path_first(&ssh, std::env::var_os("PATH").as_deref()).unwrap();
    let started = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("PATH", path)
        .arg("start")
        .output()
        .unwrap();
    assert!(started.status.success(), "{started:?}");
    r
}

#[test]
fn a_cold_named_wait_wakes_before_discovery() {
    let r = dormant();
    let verdict = r.status(&["--wait=15000", "x.test.mjs"], 0);
    assert!(r.home.join("ssh.log").exists());
    assert_eq!(verdict["selection"]["result"], "pass");
    assert_eq!(verdict["testFilesListed"].as_bool(), Some(true));
}

#[test]
fn snapshots_and_unrelated_paths_leave_the_remote_dormant() {
    let r = dormant();
    let log = r.home.join("ssh.log");
    r.status(&[], 0);
    let snapshot = r.status(&["x.test.mjs"], 3);
    assert_eq!(snapshot["remoteState"], "dormant");
    assert_eq!(snapshot["testFilesListed"].as_bool(), Some(false));
    assert_eq!(snapshot["selection"]["outcome"], "snapshot");
    r.status(&["--wait=500", "README.md"], 3);
    assert!(!log.exists());
    r.status(&["--wait=300"], 0);
    assert!(!log.exists());
}
