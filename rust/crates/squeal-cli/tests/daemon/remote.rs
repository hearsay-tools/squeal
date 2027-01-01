use super::{Repo, seed};
use squeal_json::{array, object, to_string};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

mod asleep;
mod broken_config;
mod moved_node;
mod partial;
mod status;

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
if [ -f "$HOME/gone" ]; then echo 'Connection refused' >&2; exit 255; fi
if [ -d "$HOME/older" ]; then PATH="$HOME/older:$PATH"; export PATH; fi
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

/// How the fixture's runner config stands against `HEAD` when the daemon starts.
#[derive(Clone, Copy)]
enum Config {
    /// Committed before `start`: nothing is owed, so the remote stays dormant (026 D14.3).
    Committed,
    /// Rewritten after `seed`'s commit: a dirty runner config is owed work and wakes at start.
    Dirty,
}

fn start(config: Config) -> Repo {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    fs::write(repo.root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"},"stop":{"waitMs":0}}"#).unwrap();
    if let Config::Committed = config {
        commit(&repo, "squeal.config.json");
    }
    let path = configure(&repo.root, &repo.runtime, "remote");
    let setup = repo.cli().env("PATH", path).arg("start").output().unwrap();
    assert!(setup.status.success(), "{setup:?}");
    repo
}

fn commit(repo: &Repo, path: &str) {
    for args in [
        vec!["add", "--", path],
        vec![
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-qm",
            "config",
        ],
    ] {
        let status = Command::new("git")
            .env_clear()
            .env("HOME", &repo.runtime)
            .current_dir(&repo.root)
            .args(&args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}: {status}");
    }
    let clean = repo
        .command("git")
        .args(["status", "--porcelain"])
        .output()
        .unwrap();
    assert!(
        clean.status.success() && clean.stdout.is_empty(),
        "{clean:?}"
    );
}

/// A `squeal status --json` snapshot; a snapshot is not a wake (026 D14.5).
fn snapshot(repo: &Repo) -> squeal_json::Value {
    let out = repo.cli().args(["status", "--json"]).output().unwrap();
    squeal_json::parse(std::str::from_utf8(&out.stdout).unwrap())
        .unwrap_or_else(|e| panic!("{e:?}: {out:?}"))
}

/// The remote state a snapshot reports: `remoteState` is present only as `"dormant"`.
fn remote_state(repo: &Repo) -> squeal_json::Value {
    snapshot(repo)["remoteState"].clone()
}

/// Polls the fake SSH log until `deadline`; returns when it first appeared, if it did.
fn first_ssh(repo: &Repo, deadline: Instant) -> Option<Instant> {
    let log = repo.runtime.join("ssh.log");
    loop {
        if log.exists() {
            return Some(Instant::now());
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn fast_stop_does_not_wait_for_a_dormant_remote() {
    let repo = start(Config::Committed);
    let start = repo.hook("antigravity", "session-start", "SessionStart");
    assert!(start.contains("SQUEAL · registered"), "{start}");
    let now = Instant::now();
    let stop = repo.hook_output("antigravity", "antigravity", "stop", "Stop", &[]);
    let stopped = now.elapsed();
    assert!(
        stopped < Duration::from_millis(1500),
        "{stopped:?}: {stop:?}"
    );
    assert!(stop.status.success() && stop.stdout.is_empty(), "{stop:?}");
    // Dormant beyond Stop: the dirty-config wake came 19 to 180 ms after it (391).
    let quiet = Instant::now() + Duration::from_secs(3);
    assert_eq!(
        first_ssh(&repo, quiet).map(|at| at - now),
        None,
        "woke after Stop"
    );
    let dormant = snapshot(&repo);
    assert_eq!(dormant["remoteState"], "dormant", "{dormant:?}");
    assert!(dormant["remote"].as_str().is_some(), "{dormant:?}");
    let after = Instant::now() + Duration::from_secs(1);
    assert_eq!(
        first_ssh(&repo, after),
        None,
        "the snapshot woke the remote"
    );
    // A test-relevant edit is still a wake (026 D14.5).
    fs::write(
        repo.root.join("x.test.mjs"),
        "import test from 'node:test'; test('edited',()=>{});",
    )
    .unwrap();
    let edited = Instant::now();
    let woke = first_ssh(&repo, edited + Duration::from_secs(15));
    assert!(woke.is_some(), "the edit did not wake the remote");
    eprintln!(
        "dormant: stop {stopped:?}, quiet 3 s, wake {:?} after edit",
        woke.map(|at| at - edited)
    );
}

/// Control for the fixture above: the config left dirty at start wakes the remote with no hook,
/// command or edit, so the dormant case passes only because its config is committed.
#[test]
fn dirty_runner_config_at_start_wakes_the_remote_unprompted() {
    let repo = start(Config::Dirty);
    let started = Instant::now();
    let woke = first_ssh(&repo, started + Duration::from_secs(15));
    assert!(
        woke.is_some(),
        "a dirty runner config at start did not wake the remote"
    );
    // The status line leaves dormancy: a remote line is present and not the dormant form.
    let until = started + Duration::from_secs(15);
    let line = loop {
        let status = snapshot(&repo);
        let line = status["remote"].as_str().map(str::to_owned);
        if status["remoteState"].is_null() && line.as_deref().is_some_and(|l| !l.is_empty()) {
            break line.unwrap();
        }
        assert!(
            Instant::now() < until,
            "still dormant or no remote line: {status:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(!line.contains(" dormant"), "{line}");
    eprintln!(
        "dirty: wake {:?} after start, remote {line:?}",
        woke.map(|at| at - started)
    );
}

#[test]
fn prestarted_remote_delivers_an_automatic_failure_to_agents() {
    let repo = start(Config::Committed);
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
    // Clean at start: the edit below is the only wake.
    assert_eq!(remote_state(&repo), "dormant");
    assert!(
        !repo.runtime.join("ssh.log").exists(),
        "woke before the edit"
    );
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
