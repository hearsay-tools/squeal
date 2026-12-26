//! The committed CLI, not a reconstruction of host.ts. Rust parity provides Node.
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::{
    BUNDLE_VERSION, Cancel, Client, ClientError, Event, HostRunner, HostStart, Launch,
    RUNNER_HOST_PROTOCOL,
};
use crate::runner::{Change, InvalidatedPath, Session};
use squeal_json::{Value, array, object};
use squeal_store::repos::TestFileRef;

const WAIT: Duration = Duration::from_secs(15);

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn scratch(name: &str) -> (Scratch, Launch) {
    let root = std::env::temp_dir().join(format!("wire-host-{name}-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root.clone());
    let cwd = root.canonicalize().unwrap();
    let temp = cwd.join("my temp");
    fs::create_dir(&temp).unwrap();
    let program = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let launch = Launch {
        program,
        cli: concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into(),
        cwd: cwd.clone(),
        temp: temp.clone(),
        env: [
            ("EXPECT_ROOT".into(), cwd.clone().into()),
            ("EXPECT_TEMP".into(), temp.into()),
            ("TMPDIR".into(), "/wrong".into()),
            ("VITEST_MAX_WORKERS".into(), "3".into()),
        ]
        .into(),
        nice: 0,
        sweeps: false,
    };
    (scratch, launch)
}

fn policy(tier_size: i64) -> Value {
    object! {
        "observe" => true, "coverage" => false, "coverageChildren" => false,
        "exclude" => array![], "excludeProjects" => array![], "tierSize" => tier_size,
    }
}

fn session(launch: Launch) -> Session {
    let program = &launch.program;
    let options = object! {
        "childEnv" => object!{},
        "process" => object! {
            "project" => object! {
                "name" => "unit", "node" => program.to_str().unwrap(), "argv" => array![],
                "env" => object!{}, "include" => array!["*.test.mjs"],
            },
        },
    };
    Session::start(launch, HostRunner::NodeTest, options, policy(1), WAIT).unwrap()
}

#[test]
#[ignore = "requires SQUEAL_NODE: run in Rust parity"]
fn bundle_refuses_the_wrong_version_or_protocol() {
    for (protocol, version) in [(2, BUNDLE_VERSION), (RUNNER_HOST_PROTOCOL, "0.0.0-wrong")] {
        let (_scratch, launch) = scratch("refusal");
        let handshake = HostStart {
            protocol,
            version: version.into(),
            runner: HostRunner::NodeTest,
            options: object! {},
            policy: object! {},
        };
        let command = launch.command(handshake.runner).unwrap();
        let Err(ClientError::Rejected(e)) = Client::connect(command, handshake, WAIT) else {
            panic!("expected a negative start reply")
        };
        assert_eq!(e.message, format!("runner host of Squeal {BUNDLE_VERSION} (protocol {RUNNER_HOST_PROTOCOL}) refuses a daemon of Squeal {version} (protocol {protocol})").as_str());
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE: run in Rust parity"]
fn bundled_node_test() {
    let (project, launch) = scratch("run");
    let Launch {
        ref cwd,
        ref program,
        ..
    } = launch;
    fs::write(
        cwd.join("a.test.mjs"),
        r#"
        import test from 'node:test';
        import assert from 'node:assert/strict';
        import {tmpdir} from 'node:os';
        test('worktree inputs', async () => {
            if (process.env.WAIT_FOR_STOP) await new Promise(resolve => setTimeout(resolve, 30000));
            assert.equal(process.cwd(), process.env.EXPECT_ROOT);
            assert.equal(tmpdir(), process.env.EXPECT_TEMP);
            assert.equal(process.env.TEMP, process.env.EXPECT_TEMP);
            assert.equal(process.env.TMP, process.env.EXPECT_TEMP);
            assert.equal(process.env.VITEST_MAX_WORKERS, undefined);
            assert.equal(process.env.SQUEAL_VITEST_MAX_WORKERS, '3');
            assert.equal(process.env.SQUEAL_NODE, undefined);
        });
    "#,
    )
    .unwrap();
    let expected = Command::new(program).arg("--version").output().unwrap();
    let mut client = session(launch);
    assert_eq!(client.started().version, BUNDLE_VERSION);
    assert_eq!(
        client.started().host.node_version,
        std::str::from_utf8(&expected.stdout).unwrap().trim()
    );
    assert_eq!(client.started().adapter.name, "node-test");
    let files = client.test_files(WAIT).unwrap().wait().unwrap();
    assert_eq!(files, [TestFileRef::new("unit", "a.test.mjs")]);
    let args = object! {"runId" => "r1", "logDir" => project.0.join("logs").to_str().unwrap(), "timeoutMs" => 10000};
    let run = client.run(&files, args, WAIT).unwrap();
    let report = run.wait().unwrap();
    let events: Vec<_> = std::iter::from_fn(|| client.try_event()).collect();
    assert_eq!(report["end"], "completed", "{report} {events:?}");
    assert!(
        report["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["check"]["fullName"] == "worktree inputs" && r["outcome"] == "pass"),
        "{report} {events:?}"
    );
    assert!(
        events.iter().any(|e| matches!(e, Event::Note { text, .. } if text.as_str().is_some_and(|s| s.contains("a.test.mjs")))),
        "{events:?}"
    );
    // Node's adapter finishes an edit-cancelled file. Stop is the stronger
    // signal. Wait for the host to register this run before asking for it.
    let args = object! {
        "runId" => "r2", "logDir" => project.0.join("stop").to_str().unwrap(),
        "timeoutMs" => 10000, "alive" => 20, "childEnv" => object! {"WAIT_FOR_STOP" => "1"},
    };
    let mut run = client.run(&files, args, WAIT).unwrap();
    assert!(run.try_take().is_none());
    assert_eq!(client.event_timeout(WAIT).unwrap(), Event::Alive(run.id()));
    let cancel = client
        .cancel(run.id(), Cancel::Stop, Some("stop".into()), WAIT)
        .unwrap();
    assert!(cancel.wait().unwrap());
    let partial = run.wait().unwrap();
    assert_eq!(partial["end"], "completed", "{partial}");
    assert_eq!(partial["completedFiles"], array![]);
    client.close(WAIT).unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE: run in Rust parity"]
fn discovery_and_invalidation_before_host_loss() {
    let (project, launch) = scratch("graph");
    fs::write(project.0.join("helper.mjs"), "export default 42;").unwrap();
    fs::write(
        project.0.join("a.test.mjs"),
        r#"
        import test from 'node:test';
        import helper from './helper.mjs';
        test('example', () => helper);
    "#,
    )
    .unwrap();
    let mut client = session(launch);
    assert!(client.recheck(WAIT).unwrap().is_none());
    assert!(client.global_setups(WAIT).unwrap().is_none());
    let files = client.test_files(WAIT).unwrap().wait().unwrap();
    assert_eq!(files, [TestFileRef::new("unit", "a.test.mjs")]);
    let environments = client.environment(WAIT).unwrap().wait().unwrap();
    let environment = &environments[0];
    assert_eq!(environment.runner.project, "unit");
    assert_eq!(
        environment.runner.runner_version,
        client.started().host.node_version.as_str().unwrap()
    );
    assert!(environment.observed_loads);
    assert!(environment.packages.is_some());
    let closure = client.closure(&files[0], WAIT).unwrap().wait().unwrap();
    assert_eq!(closure.test_file, files[0]);
    assert!(closure.paths.contains(&"helper.mjs".into()));
    assert!(closure.packages.is_some());
    assert!(
        closure
            .imports
            .unwrap()
            .iter()
            .any(|entry| entry.static_paths.contains(&"helper.mjs".into()))
    );
    assert!(
        !client
            .enumerate(&files[0], WAIT)
            .unwrap()
            .wait()
            .unwrap()
            .is_empty()
    );
    client.policy(policy(2)).unwrap();
    fs::write(project.0.join("dep.mjs"), "export default 42;").unwrap();
    fs::write(
        project.0.join("helper.mjs"),
        "export {default} from './dep.mjs';",
    )
    .unwrap();
    let changes = [
        InvalidatedPath {
            path: "dep.mjs".into(),
            kind: Change::Add,
        },
        InvalidatedPath {
            path: "helper.mjs".into(),
            kind: Change::Change,
        },
    ];
    let invalidated = client.invalidate(&changes, WAIT).unwrap().wait().unwrap();
    assert!(invalidated.recreated_projects.is_empty());
    let affected = client
        .affected(&["helper.mjs".into()], WAIT)
        .unwrap()
        .wait()
        .unwrap();
    assert_eq!(affected.direct, files);
    let closure = client.closure(&files[0], WAIT).unwrap().wait().unwrap();
    assert!(closure.paths.contains(&"dep.mjs".into()));
    // Lose this real host at submission without starting any test process.
    let loss = client
        .test_files(Duration::ZERO)
        .unwrap()
        .wait()
        .unwrap_err();
    assert!(matches!(
        loss,
        ClientError::Lost {
            timed_out: true,
            ..
        }
    ));
    assert_eq!(client.lost(), Some(&loss));
    assert_eq!(client.environment(WAIT).err(), Some(loss));
}
