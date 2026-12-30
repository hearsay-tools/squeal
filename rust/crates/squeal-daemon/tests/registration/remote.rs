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
use std::fs;
#[path = "remote_fixture.rs"]
mod remote_fixture;
use remote_fixture::remote_settings;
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

fn hold(repo: &Repo) -> String {
    let holds = format!("command-hold:{}", id(repo));
    let entry = r#"{"v":1,"entries":[{"token":"held","since":1,"until":9000000000000,
        "command":"test","wrapper":null,"child":null}]}"#;
    put(repo, holds.clone(), entry.into());
    holds
}

fn settle(h: &squeal_daemon::registration::Handle, name: &str) -> Value {
    let first = h
        .remote(object! {"type"=>name,"token"=>"held"}, end())
        .unwrap();
    let mut reply = Value::Null;
    wait(|| {
        let status =
            object! {"type"=>format!("{name}-status"),"requestId"=>first["requestId"].clone()};
        reply = h.remote(status, end()).unwrap();
        reply["settled"].as_bool() == Some(true)
    });
    assert!(reply["error"].is_null(), "{reply}");
    reply["outcome"].clone()
}

fn gated(name: &str) -> String {
    format!(
        r#"import {{it, inject}} from 'vitest';
import {{writeFileSync}} from 'node:fs';
it('blocked', {{timeout:60000}}, async () => {{
    writeFileSync('../{name}', inject('host'));
    await new Promise(() => {{}});
}});"#
    )
}

fn held_vitest_repo() -> Repo {
    Repo::init(|root| {
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        std::os::unix::fs::symlink(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
            root.join("node_modules/vitest"),
        )
        .unwrap();
        fs::write(root.join("package.json"), r#"{"type":"module"}"#).unwrap();
        fs::write(
            root.join("vitest.config.mjs"),
            "export default {test:{cache:false,globalSetup:['./witness.mjs']}};",
        )
        .unwrap();
        // Observe cancellation on each Vitest instance, not just free slots.
        fs::write(
            root.join("witness.mjs"),
            r#"import {writeFileSync} from 'node:fs';
export default function setup(project) {
    project.provide('host', String(process.pid));
    // Not `onCancel`: Vitest drops its listeners after the instance's first
    // run, and the edit is a later run of the worktree's own session.
    const cancel = project.vitest.cancelCurrentRun;
    project.vitest.cancelCurrentRun = function (reason) {
        writeFileSync(`../cancel-${process.pid}`, reason);
        return cancel.call(this, reason);
    };
}"#,
        )
        .unwrap();
        let policy = r#"{
            "slow":{"include":["**/a.test.mjs"],"trigger":"continuous","maxWorkers":1,"maxLoadPerCpu":100},
            "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}
        }"#;
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        fs::write(root.join("a.test.mjs"), gated("slow")).unwrap();
        fs::write(
            root.join("b.test.mjs"),
            "import {it} from 'vitest'; it('baseline', () => {});",
        )
        .unwrap();
    })
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn exec_begin_stops_both_gated_vitest_passes_before_placement() {
    let repo = held_vitest_repo();
    let (pool, capacity) = single_slot(&repo);
    let s = settings(&repo.root);
    let home = s.home.clone();
    let h = pool.start(s).unwrap();
    let started = |pass| fs::read_to_string(home.join(pass)).is_ok_and(|pid| !pid.is_empty());
    wait(|| started("slow"));
    fs::write(repo.root.join("b.test.mjs"), gated("edit")).unwrap();
    wait(|| started("edit"));
    let hosts = ["slow", "edit"].map(|name| fs::read_to_string(home.join(name)).unwrap());
    assert_ne!(hosts[0], hosts[1]);
    for pid in &hosts {
        assert!(!home.join(format!("cancel-{pid}")).exists());
    }
    assert_eq!(capacity.usage().local, 1);
    assert_eq!(capacity.usage().unleased, 1);

    hold(&repo);
    assert_eq!(settle(&h, "exec-begin")["placement"], "local");
    let held = h.refresh(false, end()).unwrap().observation;
    assert!(held.hold_until.is_some() && !held.executing, "{held:?}");
    for pid in hosts {
        let reason = fs::read_to_string(home.join(format!("cancel-{pid}"))).unwrap();
        assert_eq!(reason, "squeal-cancel");
    }

    wait(|| !h.last().unwrap().running);
    let settled = h.refresh(true, end()).unwrap();
    assert!(!settled.observation.problem && !settled.observation.last_loss);
    let files = settled.detail.unwrap().files;
    assert_eq!(files.len(), 2);
    assert!(files.iter().all(|f| !f.current));
    // The baseline and two interrupted passes all ended cleanly. A crash or
    // a timeout must not make the hold appear to have drained successfully.
    let clean: i64 = repo.read(|tx| {
        tx.query_row(
            "SELECT count(*) FROM runs WHERE end_state='completed'",
            [],
            |r| r.get(0),
        )
    });
    assert_eq!(clean, 3);
    assert_eq!(capacity.usage(), Default::default());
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
    let holds = hold(&repo);
    let begin = settle(&h, "exec-begin");
    assert_eq!(begin["placement"], "remote", "{begin}");
    let row = squeal_json::parse(&read(&repo, &holds).unwrap()).unwrap();
    assert_eq!(row["entries"][0]["remoteMachineId"], begin["machineId"]);
    assert_eq!(settle(&h, "exec-end")["kind"], "swept");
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
#[path = "remote_taken.rs"]
mod taken;

#[test]
#[ignore = "requires paired Node executables"]
fn no_install_blocks_remote_only_discovery_and_runs_until_install() {
    let (repo, settings) = remote_fixture::fixture("not-run", false, "remote");
    fs::write(
        repo.root.join("package.json"),
        r#"{"dependencies":{"example":"2"}}"#,
    )
    .unwrap();
    // An eager transport may connect before the scheduler, also in stable.
    // Observe the runner protocol, not the presence of the SSH process.
    let calls = settings.home.join("calls");
    let lock = repo.root.join("node_modules/.package-lock.json");
    fs::write(&lock, "{}").unwrap();
    let fingerprint = squeal_remote::blob_cache::installed_fingerprint(&repo.root).unwrap();
    fs::remove_file(&lock).unwrap();
    let peer = object! {
        "trace"=>true, "files"=>squeal_json::array!["x.test.mjs","y.test.mjs"],
        "core"=>object!{"platform"=>remote_fixture::PEER,"installedDependencies"=>fingerprint}
    };
    fs::write(
        settings.home.join("peer.json"),
        squeal_json::to_string(&peer),
    )
    .unwrap();
    let pool = owners(&repo);
    let h = pool.start(settings).unwrap();
    let first = h.refresh(true, end()).unwrap();
    assert!(first.observation.awaiting_install);
    assert_eq!(first.observation.hosts, 0);
    let trace = || fs::read_to_string(&calls).unwrap_or_default();
    wait(|| trace().contains("start node-test"));
    assert!(h.refresh(true, end()).unwrap().observation.awaiting_install);
    assert!(!trace().contains("testFiles"));
    assert!(!trace().contains("run "));
    fs::write(lock, "{}").unwrap();
    wait(|| trace().contains("there run"));
    assert!(!h.retire(end()).unwrap().failed);
}
