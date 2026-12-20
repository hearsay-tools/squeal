use super::{Repo, seed};
use squeal_json::{array, object, to_string};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    time::{Duration, Instant},
};

pub(crate) fn configure(root: &Path, home: &Path, planning: &str) -> std::ffi::OsString {
    let config = home.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let remote = object! {
        "target"=>"fake", "start"=>"on-demand", "runners"=>array!["node-test"],
        "lanes"=>"all", "planning"=>planning, "whenLost"=>"not-run",
        "diskCheck"=>object!{"enabled"=>false}
    };
    let settings = object! {"repositories"=>object!{root.to_str().unwrap()=>remote}};
    fs::write(config.join("pools.json"), to_string(&settings)).unwrap();
    let ssh = home.join("ssh");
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
case "$cmd" in
  *" runner-host "*)
    if [ -f ../slow-list ]; then
      while IFS= read -r line; do
        case "$line" in
          *'"m":"testFiles"'*) echo listing >> ../listings; sleep 1 ;;
        esac
        printf '%s\n' "$line"
      done | sh -c "$cmd"
      exit $?
    fi ;;
esac
exec sh -c "$cmd"
"#,
    )
    .unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o700)).unwrap();
    squeal_worktree::path_first(&ssh, std::env::var_os("PATH").as_deref()).unwrap()
}

fn start() -> Repo {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    fs::write(repo.root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"},"stop":{"waitMs":0}}"#).unwrap();
    let path = configure(&repo.root, &repo.runtime, "remote");
    let setup = repo.cli().env("PATH", path).arg("start").output().unwrap();
    assert!(setup.status.success(), "{setup:?}");
    repo
}

#[test]
fn fast_stop_does_not_wait_for_a_dormant_remote() {
    let repo = start();
    let start = repo.hook("antigravity", "session-start", "SessionStart");
    assert!(start.contains("SQUEAL · registered"), "{start}");
    let now = Instant::now();
    let stop = repo.hook_output("antigravity", "antigravity", "stop", "Stop", &[]);
    assert!(
        now.elapsed() < Duration::from_millis(1500),
        "{:?}: {stop:?}",
        now.elapsed()
    );
    assert!(!repo.runtime.join("ssh.log").exists());
    assert!(stop.status.success() && stop.stdout.is_empty(), "{stop:?}");
}

#[test]
fn prestarted_remote_delivers_an_automatic_failure_to_agents() {
    let repo = start();
    let agent = |harness: &str, name: &str, event: &str| {
        let output = repo.hook_output(
            harness,
            harness,
            name,
            event,
            &[("HSQ_HANDOFF_FILE", "fixture")],
        );
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{harness} {name}: {output:?}"
        );
        String::from_utf8(output.stdout).unwrap()
    };
    for h in ["claude-code", "antigravity", "codex"] {
        assert!(agent(h, "session-start", "SessionStart").contains("SQUEAL · registered"));
    }
    fs::write(
        repo.root.join("x.test.mjs"),
        "import test from 'node:test'; test('edit',()=>{throw Error('intentional')});",
    )
    .unwrap();
    // Observe the watcher without asking for a refresh, wake or run.
    let db = rusqlite::Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
    let until = Instant::now() + Duration::from_secs(15);
    while !db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM results WHERE outcome='fail' AND revision>0)",
            [],
            |row| row.get::<_, bool>(0),
        )
        .unwrap()
    {
        assert!(Instant::now() < until, "no automatic failure");
        std::thread::sleep(Duration::from_millis(50));
    }
    for (h, name, event) in [
        ("claude-code", "post-tool-use", "PostToolUse"),
        ("antigravity", "pre-invocation", "PreInvocation"),
        ("codex", "stop", "Stop"),
    ] {
        let msg = agent(h, name, event);
        assert!(
            msg.contains("FAIL") && msg.contains("intentional"),
            "{h}: {msg}"
        );
    }
}
