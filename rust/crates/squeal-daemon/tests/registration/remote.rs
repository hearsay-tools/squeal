use crate::engine::*;
use squeal_json::{Value, object};

#[test]
fn remembered_remote_requests_require_a_hold_and_preserve_the_action() {
    let repo = Repo::new();
    let handle = owners(&repo).start(settings(&repo.root)).unwrap();
    for (action, token) in [
        ("remote-sleep", false),
        ("exec-begin", true),
        ("exec-end", true),
        ("exec-reconcile", false),
        ("remote-reach-now", false),
    ] {
        let payload = if token {
            object! {"type"=>action,"token"=>"absent"}
        } else {
            object! {"type"=>action}
        };
        let first = handle.remote(payload, end()).unwrap();
        assert_eq!(first["settled"], Value::Bool(false));
        let mut reply = Value::Null;
        wait(|| {
            reply=handle.remote(object!{"type"=>format!("{action}-status"),"requestId"=>first["requestId"].clone()},end()).unwrap();
            reply["settled"] == Value::Bool(true)
        });
        assert_eq!(reply["type"], action);
        assert_eq!(reply["requestId"], first["requestId"]);
        if action == "exec-begin" {
            assert_eq!(
                reply["error"],
                "no squeal hold of token absent holds this worktree"
            );
        } else {
            assert_eq!(reply["error"], Value::Null);
        }
    }
    assert!(
        handle
            .remote(object! {"type"=>"exec-begin","token"=>""}, end())
            .is_err()
    );
    assert!(!handle.retire(end()).unwrap().failed);
}

use rusqlite::OptionalExtension;
use squeal_daemon::{
    socket::Settings,
    writer::{Completion, Job, Priority},
};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};
fn id(repo: &Repo) -> String {
    squeal_store::layout::worktree_id_of_real_path(repo.root.to_str().unwrap())
}
fn read(repo: &Repo, key: &str) -> Option<String> {
    repo.read(|tx| {
        tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
            .optional()
    })
}
fn put(repo: &Repo, key: String, value: String) {
    let mut ticket = repo
        .writer
        .submit(Job::new(id(repo), Priority::Edit, move |tx| {
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
                [&key, &value],
            )
        }))
        .unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(1)) => true,
        other => panic!("{other:?}"),
    });
}
fn remote_settings(repo: &Repo, planning: &str) -> Settings {
    let mut s = settings(&repo.root);
    let config = s.home.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let pools = object! {"repositories"=>object!{repo.root.to_str().unwrap()=>object!{
        "target"=>"fake","start"=>"on-demand","runners"=>squeal_json::array!["node-test"],"lanes"=>"all","planning"=>planning,"whenLost"=>"not-run","diskCheck"=>object!{"enabled"=>false}
    }}};
    fs::write(config.join("pools.json"), squeal_json::to_string(&pools)).unwrap();
    let mut child = Command::new("/bin/sh")
        .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "script"])
        .arg(s.home.join("ssh"))
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            br##"#!/bin/sh
set -eu
: > "$HOME/entered"
if [ -f "$HOME/peer.cjs" ]; then
 cd "$HOME"
 for cmd; do :; done
 case "$cmd" in
  *" runner-host "*) exec node peer.cjs;;
  *) PATH="$PATH:/bin:/usr/bin" exec sh -c "$cmd";;
 esac
fi
i=0
while [ ! -f "$HOME/release" ] && [ "$i" -lt 200 ]; do /bin/sleep 0.05; i=$((i+1)); done
if [ ! -f "$HOME/exec" ]; then exit 255; fi
PATH="$PATH:/usr/bin:/bin"
HOME="$HOME/there"
export HOME
mkdir -p "$HOME"
cd "$HOME"
for cmd; do :; done
exec sh -c "$cmd"
"##,
        )
        .unwrap();
    assert!(child.wait().unwrap().success());
    s.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(
            &s.home.join("ssh"),
            s.env
                .get(std::ffi::OsStr::new("PATH"))
                .map(|p| p.as_os_str()),
        )
        .unwrap(),
    );
    s
}

#[test]
#[ignore = "requires paired Node executables"]
fn dormant_listing_wakes_for_code_and_never_owns_the_writer_while_ssh_waits() {
    let repo = Repo::live(BLOCK, true);
    let s = remote_settings(&repo, "remote");
    let notes = format!("notes.{}", id(&repo));
    let mut rows = vec![object! {"text"=>"unrelated","topic"=>"other"}];
    for i in 0..19 {
        rows.push(object! {"text"=>format!("old {i}"),"topic"=>"remote-lane"});
    }
    put(
        &repo,
        notes.clone(),
        squeal_json::to_string(&Value::Array(rows)),
    );
    let home = s.home.clone();
    let h = owners(&repo).start(s).unwrap();
    let summary = format!("remote-summary:{}", id(&repo));
    wait(|| h.last().is_ok() && read(&repo, &summary).is_some_and(|s| s.contains("dormant")));
    assert!(!home.join("entered").exists());
    fs::write(repo.root.join("README.md"), "docs only").unwrap();
    wait(|| h.last().unwrap().revision > 0);
    assert!(!home.join("entered").exists());
    fs::write(repo.root.join("repo.mjs"), "export default 2;").unwrap();
    wait(|| home.join("entered").exists());
    put(&repo, "test-while-waiting".into(), "ok".into());
    assert_eq!(read(&repo, "test-while-waiting").as_deref(), Some("ok"));
    fs::write(home.join("release"), "").unwrap();
    wait(|| {
        read(&repo, &format!("notes.{}", id(&repo)))
            .is_some_and(|s| s.contains("runner testFiles failed:") && s.contains("not-planned"))
    });
    let rows = squeal_json::parse(&read(&repo, &notes).unwrap()).unwrap();
    let rows = rows.as_array().unwrap();
    let lane = rows
        .iter()
        .filter(|v| v["topic"] == "remote-lane")
        .collect::<Vec<_>>();
    assert_eq!(
        lane.last().unwrap()["revision"],
        h.last().unwrap().revision,
        "{rows:?}"
    );
    assert!(
        lane.len() <= 3 && rows[0]["text"] == "unrelated",
        "{rows:?}"
    );
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn exec_begin_marks_the_held_command_and_end_sweeps_the_fake_tree() {
    let repo = Repo::live(BLOCK, false);
    let s = remote_settings(&repo, "local");
    for file in ["release", "exec"] {
        fs::write(s.home.join(file), "").unwrap();
    }
    let h = owners(&repo).start(s).unwrap();
    let holds = format!("command-hold:{}", id(&repo));
    put(&repo,holds.clone(),r#"{"v":1,"entries":[{"token":"held","since":1,"until":9000000000000,"command":"test","wrapper":null,"child":null}]}"#.into());
    let settle = |name: &str| {
        let first = h
            .remote(object! {"type"=>name,"token"=>"held"}, end())
            .unwrap();
        let mut reply = Value::Null;
        wait(|| {
            reply=h.remote(object!{"type"=>format!("{name}-status"),"requestId"=>first["requestId"].clone()},end()).unwrap();
            reply["settled"].as_bool() == Some(true)
        });
        assert!(reply["error"].is_null(), "{reply}");
        reply["outcome"].clone()
    };
    let begin = settle("exec-begin");
    assert_eq!(begin["placement"], "remote", "{begin}");
    let row = squeal_json::parse(&read(&repo, &holds).unwrap()).unwrap();
    assert_eq!(row["entries"][0]["remoteMachineId"], begin["machineId"]);
    assert_eq!(settle("exec-end")["kind"], "swept");
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
fn startup_prune_uses_the_registered_xdg_roots_and_never_gates_readiness() {
    let repo = Repo::new();
    let mut s = settings(&repo.root);
    let home = s.home.clone();
    let config = home.join("config");
    let state = home.join("state");
    s.env
        .insert("XDG_CONFIG_HOME".into(), config.clone().into());
    s.env.insert("XDG_STATE_HOME".into(), state.clone().into());
    for dir in [&config, &state, &home.join(".local/state")] {
        fs::create_dir_all(dir.join("squeal")).unwrap();
    }
    let marker = home.join("pruning");
    let release = squeal_json::array![
        "/bin/sh",
        "-c",
        r#"echo "$SQUEAL_RELEASE_REASON" > "$HOME/pruning"; i=0; while [ ! -f "$HOME/go" ] && [ "$i" -lt 200 ]; do /bin/sleep 0.05; i=$((i+1)); done"#
    ];
    let lane = object! {"provider"=>"command","providerConfig"=>object!{"acquire"=>squeal_json::array!["unused"],"release"=>release}};
    fs::write(
        config.join("squeal/pools.json"),
        squeal_json::to_string(&object! {"repositories"=>object!{"/elsewhere"=>lane}}),
    )
    .unwrap();
    let record = object! {"provider"=>"command","id"=>"cmd:gone","worktreeId"=>"gone","worktreeRoot"=>home.join("removed").to_str().unwrap(),"repositoryKey"=>"/elsewhere","destination"=>"fake","sshArgs"=>squeal_json::array![],"places"=>object!{"node"=>"node","cache"=>"c"},"capabilities"=>object!{"hasGitRepository"=>false,"sleepOnIdle"=>false,"ephemeralHostKey"=>false},"status"=>"detached","createdAt"=>1,"lastUsedAt"=>2};
    let data = squeal_json::to_string(&object! {"v"=>1,"machines"=>squeal_json::array![record]});
    let registry = state.join("squeal/remote-machines.json");
    let sentinel = home.join(".local/state/squeal/remote-machines.json");
    for path in [&registry, &sentinel] {
        fs::write(path, &data).unwrap();
    }
    let h = owners(&repo).start(s).unwrap();
    wait(|| {
        assert!(!h.finished());
        marker.exists() && h.last().is_ok()
    });
    assert!(fs::read_to_string(&registry).unwrap().contains("cmd:gone"));
    fs::write(home.join("go"), "").unwrap();
    wait(|| !fs::read_to_string(&registry).unwrap().contains("cmd:gone"));
    assert_eq!(fs::read_to_string(sentinel).unwrap(), data);
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn outage_survives_restart_until_a_proven_remote_failure_replaces_it() {
    let repo = Repo::live(
        "import test from 'node:test';test('red',()=>{throw new Error('red')})",
        true,
    );
    let s = remote_settings(&repo, "local");
    let owners = owners(&repo);
    fs::write(s.home.join("release"), "").unwrap();
    let h = owners.start(s.clone()).unwrap();
    wait(|| h.last().is_ok());
    let files = vec![squeal_store::repos::TestFileRef::new("app", "x.test.mjs")];
    h.request(files.clone(), 5000, end()).unwrap();
    wait(|| read(&repo, "unknown-runs").is_some());
    let unknown = squeal_json::parse(&read(&repo, "unknown-runs").unwrap()).unwrap();
    assert_eq!(
        unknown[0]["notRun"]["kind"], "remote-unreachable",
        "{unknown}"
    );
    assert_eq!(unknown[0]["testFile"], files[0].json());
    assert!(!h.retire(end()).unwrap().failed);
    fs::write(s.home.join("exec"), "").unwrap();
    let h = owners.start(s).unwrap();
    wait(|| h.last().is_ok());
    h.request(files.clone(), 5000, end()).unwrap();
    wait(|| read(&repo, "failed-run-remotes").is_some());
    let failures = squeal_json::parse(&read(&repo, "failed-run-remotes").unwrap()).unwrap();
    assert_eq!(
        failures.as_object().unwrap().iter().next().unwrap().1[files[0].id().as_str()],
        "fake"
    );
    assert_eq!(read(&repo, "unknown-runs").as_deref(), Some("[]"));
    assert!(!h.retire(end()).unwrap().failed);
}
#[path = "remote_dormant.rs"]
mod dormant;
#[path = "remote_results.rs"]
mod results;
